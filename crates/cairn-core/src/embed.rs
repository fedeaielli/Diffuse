use crate::model::{EMBEDDING_DIM, EMBEDDING_MODEL};
#[cfg(feature = "candle-ref")]
use crate::model::MAX_SEQUENCE_TOKENS;
#[cfg(feature = "candle-ref")]
use candle_core::{DType, Device, Tensor};
#[cfg(feature = "candle-ref")]
use candle_nn::VarBuilder;
#[cfg(feature = "candle-ref")]
use candle_transformers::models::bert::{BertModel, Config};
use fastembed::{
    EmbeddingModel, InitOptionsUserDefined, QuantizationMode, TextEmbedding, TextInitOptions,
    TokenizerFiles, UserDefinedEmbeddingModel,
};
use std::fs;
use std::sync::Mutex;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
#[cfg(feature = "candle-ref")]
use tokenizers::Tokenizer;

#[derive(Debug, thiserror::Error)]
pub enum EmbedError {
    #[cfg(feature = "candle-ref")]
    #[error("candle: {0}")]
    Candle(#[from] candle_core::Error),
    #[error("tokenizer: {0}")]
    Tokenizer(#[from] tokenizers::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("http: {0}")]
    Http(#[from] reqwest::Error),
    #[error("fastembed: {0}")]
    FastEmbed(#[from] fastembed::Error),
    #[error("model is not loaded")]
    NotLoaded,
    #[error("model integrity: {0}")]
    Integrity(String),
}

pub type Result<T> = std::result::Result<T, EmbedError>;

const SUPPLY_CHAIN: &str = include_str!("../../../fixtures/supply-chain.json");

fn sha256_file(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    let mut file = fs::File::open(path)?;
    std::io::copy(&mut file, &mut hasher)?;
    Ok(format!("{:x}", hasher.finalize()))
}

/// Pin the HF revision and file hashes so a change on `main` cannot silently
/// replace the weights. Files not downloaded yet are checked on first use.
pub fn verify_model_files(cache_dir: &Path) -> Result<()> {
    let pin: serde_json::Value = serde_json::from_str(SUPPLY_CHAIN)?;
    let root = cache_dir.join(EMBEDDING_MODEL.replace('/', "--"));
    for (rel, expected) in pin["model"]["files"]
        .as_object()
        .ok_or_else(|| EmbedError::Integrity("missing model pins".into()))?
    {
        let path = if rel == "onnx/model.onnx" {
            let snapshots = cache_dir.join("fastembed").join(root.file_name().unwrap_or_default()).join("snapshots");
            let Some(snapshot) = fs::read_dir(&snapshots)
                .ok()
                .and_then(|mut d| d.next())
                .and_then(|e| e.ok())
                .map(|e| e.path())
            else {
                continue;
            };
            snapshot.join("onnx/model.onnx")
        } else {
            root.join(rel)
        };
        if !path.exists() {
            continue;
        }
        let got = sha256_file(&path)?;
        if got != *expected.as_str().unwrap_or_default() {
            return Err(EmbedError::Integrity(format!(
                "{}: got {got}, expected {}",
                path.display(),
                expected
            )));
        }
    }
    Ok(())
}

/// Return freed glibc arena pages to the OS. ORT's tensor arena is separate
/// and may not shrink: measure before relying on this to lower idle RSS.
#[cfg(target_os = "linux")]
pub fn trim_heap() {
    unsafe {
        libc::malloc_trim(0);
    }
}
#[cfg(not(target_os = "linux"))]
pub fn trim_heap() {}


pub trait Embedder {
    fn model_id(&self) -> &str;
    fn dim(&self) -> usize;
    /// `is_query` selects the `query: ` prefix; passages use `passage: `.
    fn embed(&self, texts: &[String], is_query: bool) -> Result<Vec<Vec<f32>>>;
}

/// Deterministic hashed character trigrams. Used by CI and for pipeline tests:
/// no 470 MB download, no network, same trait as the real embedder.
pub struct FakeEmbedder {
    dim: usize,
}

impl FakeEmbedder {
    pub fn new() -> Self {
        Self { dim: EMBEDDING_DIM }
    }
}

impl Default for FakeEmbedder {
    fn default() -> Self {
        Self::new()
    }
}

impl Embedder for FakeEmbedder {
    fn model_id(&self) -> &str {
        "fake-trigram"
    }
    fn dim(&self) -> usize {
        self.dim
    }
    fn embed(&self, texts: &[String], _is_query: bool) -> Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|t| trigram_vector(t, self.dim)).collect())
    }
}

fn trigram_vector(text: &str, dim: usize) -> Vec<f32> {
    let lower = text.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let mut vec = vec![0.0f32; dim];
    for window in chars.windows(3) {
        let gram: String = window.iter().collect();
        let hash = blake3::hash(gram.as_bytes());
        let bytes = hash.as_bytes();
        let bucket = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize % dim;
        let sign = if bytes[4] & 1 == 0 { 1.0 } else { -1.0 };
        vec[bucket] += sign;
    }
    if vec.iter().all(|v| *v == 0.0) {
        for (i, b) in lower.as_bytes().iter().take(dim).enumerate() {
            vec[i] = *b as f32;
        }
    }
    let norm = vec.iter().map(|x| x * x).sum::<f32>().sqrt().max(1e-12);
    vec.iter_mut().for_each(|x| *x /= norm);
    vec
}

/// Pivot from M0.5: ONNX Runtime with the same multilingual-e5-small weights.
/// ONNX is ~10x faster than candle on CPU here; packaging has to ship the
/// ort shared library on both platforms.
pub struct OnnxEmbedder {
    model: Mutex<TextEmbedding>,
    model_id: &'static str,
}

/// Samples per ORT run and an estimated-token cap on the same run. Bounding
/// the tokens bounds the attention buffers, which dominate peak RSS.
const EMBED_MAX_SAMPLES: usize = 32;
const EMBED_TOKEN_BUDGET: usize = 1024;

/// e5-small saturates around 8 ORT threads; 20 made indexing slower in the
/// M0.5 bench (9.6 vs 15.4 chunks/s). Cap on smaller machines too.
fn ort_threads() -> Option<usize> {
    std::thread::available_parallelism()
        .ok()
        .map(|n| n.get().min(8))
}

/// Byte-based token estimate. XLM-R spends ~3-4 bytes per token on Latin text
/// and ~2-3 on CJK, so dividing by three is close on both.
fn embed_cost(text: &str) -> usize {
    (text.len() / 3).max(1)
}

/// Pack similar-length texts into batches before ORT pads them to the longest
/// member. Returns original indices so callers can scatter vectors back.
fn plan_batches(inputs: &[String]) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..inputs.len()).collect();
    order.sort_by_key(|&i| (embed_cost(&inputs[i]), i));
    let mut batches = Vec::new();
    let mut batch = Vec::with_capacity(EMBED_MAX_SAMPLES.min(inputs.len()));
    let mut total = 0;
    for i in order {
        let cost = embed_cost(&inputs[i]);
        if !batch.is_empty()
            && (batch.len() >= EMBED_MAX_SAMPLES || total + cost > EMBED_TOKEN_BUDGET)
        {
            batches.push(std::mem::take(&mut batch));
            total = 0;
        }
        batch.push(i);
        total += cost;
    }
    if !batch.is_empty() {
        batches.push(batch);
    }
    batches
}

impl OnnxEmbedder {
    /// Runs one planned batch and scatters results back to input order.
    fn embed_batches(
        &self,
        model: &mut TextEmbedding,
        inputs: &[String],
    ) -> Result<Vec<Vec<f32>>> {
        let mut out = vec![Vec::new(); inputs.len()];
        for batch in plan_batches(inputs) {
            let texts: Vec<&str> = batch.iter().map(|&i| inputs[i].as_str()).collect();
            let vectors = model.embed(&texts, Some(texts.len()))?;
            for (&i, v) in batch.iter().zip(vectors) {
                out[i] = v;
            }
        }
        Ok(out)
    }

    pub fn load(cache_dir: impl AsRef<Path>) -> Result<Self> {
        let mut options = TextInitOptions::new(EmbeddingModel::MultilingualE5Small)
            .with_cache_dir(cache_dir.as_ref().join("fastembed"));
        if let Some(n) = ort_threads() {
            options = options.with_intra_threads(n);
        }
        let model = TextEmbedding::try_new(options)?;
        verify_model_files(cache_dir.as_ref())?;
        Ok(Self {
            model: Mutex::new(model),
            model_id: "intfloat/multilingual-e5-small:onnx",
        })
    }

    /// Same weights, ORT dynamic int8 quantisation at load. Used by the M0.5
    /// quality check; v1 switches here only if recall/MRR hold on the holdout.
    pub fn load_quantized(cache_dir: impl AsRef<Path>) -> Result<Self> {
        let root = cache_dir
            .as_ref()
            .join("fastembed")
            .join("models--intfloat--multilingual-e5-small")
            .join("snapshots");
        let snapshot = fs::read_dir(root)?
            .next()
            .ok_or(EmbedError::NotLoaded)?
            ?
            .path();
        let files = TokenizerFiles {
            tokenizer_file: fs::read(snapshot.join("tokenizer.json"))?,
            config_file: fs::read(snapshot.join("config.json"))?,
            special_tokens_map_file: fs::read(snapshot.join("special_tokens_map.json"))?,
            tokenizer_config_file: fs::read(snapshot.join("tokenizer_config.json"))?,
        };
        let onnx = fs::read(snapshot.join("onnx/model.onnx"))?;
        let model =
            UserDefinedEmbeddingModel::new(onnx, files).with_quantization(QuantizationMode::Dynamic);
        let mut init = InitOptionsUserDefined::new();
        if let Some(n) = ort_threads() {
            init = init.with_intra_threads(n);
        }
        let model = TextEmbedding::try_new_from_user_defined(model, init)?;
        Ok(Self {
            model: Mutex::new(model),
            model_id: "intfloat/multilingual-e5-small:onnx-int8",
        })
    }
}

impl Embedder for OnnxEmbedder {
    fn model_id(&self) -> &str {
        // Different ids: fp32/int8/candle vectors must never mix in one index.
        self.model_id
    }
    fn dim(&self) -> usize {
        EMBEDDING_DIM
    }
    fn embed(&self, texts: &[String], is_query: bool) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let prefix = if is_query { "query: " } else { "passage: " };
        let inputs: Vec<String> = texts.iter().map(|t| format!("{prefix}{t}")).collect();
        let mut model = self
            .model
            .lock()
            .map_err(|_| EmbedError::NotLoaded)?;
        Ok(self.embed_batches(&mut model, &inputs)?)
    }
}

/// Local multilingual-e5-small through candle. The model is BERT with an
/// XLM-R tokenizer; candle's `BertModel` is the correct loader here.
/// Behind `candle-ref` only: it is a benchmark reference, not v1 runtime.
#[cfg(feature = "candle-ref")]
pub struct CandleEmbedder {
    model: BertModel,
    tokenizer: Tokenizer,
    device: Device,
}

#[cfg(feature = "candle-ref")]
impl CandleEmbedder {
    pub fn load(cache_dir: impl AsRef<Path>) -> Result<Self> {
        let dir = cache_dir.as_ref().join(EMBEDDING_MODEL.replace('/', "--"));
        fs::create_dir_all(&dir)?;
        ensure_model_files(&dir)?;

        let config_str = fs::read_to_string(dir.join("config.json"))?;
        let config: Config = serde_json::from_str(&config_str)?;
        let tokenizer = Tokenizer::from_file(dir.join("tokenizer.json"))?;
        let device = Device::Cpu;
        let weights = dir.join("model.safetensors");
        let vb = unsafe { VarBuilder::from_mmaped_safetensors(&[weights], DType::F32, &device)? };
        let model = BertModel::load(vb, &config)?;
        Ok(Self {
            model,
            tokenizer,
            device,
        })
    }

    pub fn cache_dir(base: impl AsRef<Path>) -> PathBuf {
        base.as_ref().join("models")
    }
}

#[cfg(feature = "candle-ref")]
fn ensure_model_files(dir: &Path) -> Result<()> {
    download_files(dir, &["config.json", "tokenizer.json", "model.safetensors"])
}

fn download_files(dir: &Path, names: &[&str]) -> Result<()> {
    let base = format!("https://huggingface.co/{EMBEDDING_MODEL}/resolve/main");
    for name in names {
        let dest = dir.join(name);
        if dest.exists() && fs::metadata(&dest)?.len() > 0 {
            continue;
        }
        eprintln!("downloading {name} (model.safetensors is ~470 MB, once)...");
        let url = format!("{base}/{name}");
        let mut response = reqwest::blocking::get(&url)?.error_for_status()?;
        let mut file = fs::File::create(&dest)?;
        let mut buf = [0u8; 1024 * 1024];
        loop {
            let n = response.read(&mut buf)?;
            if n == 0 {
                break;
            }
            file.write_all(&buf[..n])?;
        }
        file.flush()?;
    }
    Ok(())
}

/// Only the tokenizer (a few MB), for CI and for the fake embedder.
pub fn tokenizer_file(cache_dir: impl AsRef<Path>) -> Result<PathBuf> {
    let dir = cache_dir
        .as_ref()
        .join(EMBEDDING_MODEL.replace('/', "--"));
    fs::create_dir_all(&dir)?;
    download_files(&dir, &["tokenizer.json"])?;
    verify_model_files(cache_dir.as_ref())?;
    Ok(dir.join("tokenizer.json"))
}

/// Read-only probe: opening the settings panel must not start a download.
pub fn tokenizer_cached(cache_dir: impl AsRef<Path>) -> Option<PathBuf> {
    let path = cache_dir
        .as_ref()
        .join(EMBEDDING_MODEL.replace('/', "--"))
        .join("tokenizer.json");
    path.is_file().then_some(path)
}

#[cfg(feature = "candle-ref")]
impl Embedder for CandleEmbedder {
    fn model_id(&self) -> &str {
        EMBEDDING_MODEL
    }
    fn dim(&self) -> usize {
        EMBEDDING_DIM
    }

    fn embed(&self, texts: &[String], is_query: bool) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let prefix = if is_query { "query: " } else { "passage: " };
        let prefixed: Vec<String> = texts.iter().map(|t| format!("{prefix}{t}")).collect();
        let encodings = self.tokenizer.encode_batch(prefixed, true)?;
        let max_len = encodings
            .iter()
            .map(|e| e.get_ids().len())
            .max()
            .unwrap_or(0)
            .min(MAX_SEQUENCE_TOKENS);
        let batch = texts.len();
        let mut ids = Vec::with_capacity(batch * max_len);
        let mut mask = Vec::with_capacity(batch * max_len);
        for enc in &encodings {
            let row = enc.get_ids();
            let mrow = enc.get_attention_mask();
            for i in 0..max_len {
                ids.push(*row.get(i).unwrap_or(&0));
                mask.push(*mrow.get(i).unwrap_or(&0));
            }
        }
        let input_ids = Tensor::from_vec(ids, (batch, max_len), &self.device)?;
        let attention_mask = Tensor::from_vec(mask, (batch, max_len), &self.device)?;
        let token_types = Tensor::zeros_like(&input_ids)?;
        let hidden = self.model.forward(&input_ids, &token_types, Some(&attention_mask))?;

        // Mean pooling over non-padding tokens, then L2 normalise for cosine.
        let mask_f = attention_mask.to_dtype(DType::F32)?.unsqueeze(2)?;
        let summed = hidden.broadcast_mul(&mask_f)?.sum(1)?;
        let counts = mask_f.sum(1)?;
        let eps = Tensor::full(1e-6f32, counts.shape(), &self.device)?;
        let pooled = summed.broadcast_div(&counts.add(&eps)?)?;
        let norm = pooled.sqr()?.sum_keepdim(1)?.sqrt()?;
        let eps2 = Tensor::full(1e-6f32, norm.shape(), &self.device)?;
        let normalized = pooled.broadcast_div(&norm.add(&eps2)?)?;
        Ok(normalized.to_vec2::<f32>()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fake_embedder_is_deterministic_and_normalised() {
        let e = FakeEmbedder::new();
        let v = e.embed(&["fattura elettronica".into()], false).unwrap();
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].len(), EMBEDDING_DIM);
        assert_eq!(v, e.embed(&["fattura elettronica".into()], false).unwrap());
        let norm: f32 = v[0].iter().map(|x| x * x).sum();
        assert!((norm - 1.0).abs() < 1e-4);
    }

    #[test]
    fn embed_batches_are_bounded_and_keep_every_index() {
        let inputs: Vec<String> = (0..200)
            .map(|i| "a".repeat(100 * (i % 4 + 1)))
            .collect();
        let batches = plan_batches(&inputs);
        let mut seen: Vec<usize> = batches.iter().flatten().copied().collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..inputs.len()).collect::<Vec<_>>());
        for batch in &batches {
            assert!(batch.len() <= EMBED_MAX_SAMPLES);
            assert!(
                batch.iter().map(|&i| embed_cost(&inputs[i])).sum::<usize>()
                    <= EMBED_TOKEN_BUDGET
            );
            let costs: Vec<usize> = batch.iter().map(|&i| embed_cost(&inputs[i])).collect();
            assert!(costs.iter().copied().max().unwrap() <= costs.iter().copied().min().unwrap() * 4);
        }
    }

    /// Manual RSS probe: `cargo test -p cairn-core --release rss_probe -- --ignored --nocapture`.
    #[test]
    #[ignore = "manual RSS probe, needs models/"]
    fn rss_probe_unload_releases_memory() {
        fn rss() -> String {
            let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
            let fields: Vec<&str> = status
                .lines()
                .filter(|l| l.starts_with("VmRSS:") || l.starts_with("VmHWM:"))
                .collect();
            fields.join(" ")
        }
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../models");
        eprintln!("before        {}", rss());
        let embedder = OnnxEmbedder::load(&dir).unwrap();
        eprintln!("after load    {}", rss());
        let v = embedder.embed(&["passage: prova".to_string()], false).unwrap();
        eprintln!("after embed   {} dim={}", rss(), v[0].len());
        drop(embedder);
        std::thread::sleep(std::time::Duration::from_millis(500));
        eprintln!("after drop    {}", rss());
        trim_heap();
        std::thread::sleep(std::time::Duration::from_millis(500));
        eprintln!("after trim    {}", rss());
        let started = std::time::Instant::now();
        let reloaded = OnnxEmbedder::load(&dir).unwrap();
        eprintln!("reload        {:?} {}", started.elapsed(), rss());
        drop(reloaded);
    }

    #[test]
    fn trigram_vectors_of_similar_text_are_close() {
        let a = trigram_vector("fattura elettronica", EMBEDDING_DIM);
        let b = trigram_vector("fatture elettroniche", EMBEDDING_DIM);
        let dot: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
        assert!(dot > 0.0, "expected positive similarity, got {dot}");
    }
}
