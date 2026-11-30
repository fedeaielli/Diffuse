use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use fastembed::{
    InitOptionsUserDefined, Pooling, TextEmbedding, TokenizerFiles, UserDefinedEmbeddingModel,
};
use sha2::{Digest, Sha256};

use crate::error::{Error, Result};

/// The RAG core never talks to a provider directly through the embedder: this
/// trait is the seam that lets the CLI and CI run without the ONNX model.
pub trait Embedder: Send + Sync {
    fn model_id(&self) -> &str;
    fn dim(&self) -> usize;
    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>>;
    fn embed_query(&self, text: &str) -> Result<Vec<f32>> {
        Ok(self.embed_passages(&[text])?.pop().unwrap_or_default())
    }
}

/// Pinned int8 ONNX of `intfloat/multilingual-e5-small`. The spike measured
/// 113 MB, ~140 chunks/s and 647 MB RSS on AVX2; the fp32 file is 470 MB for no
/// visible retrieval gain on this corpus.
pub const E5_ONNX_URL: &str = "https://huggingface.co/intfloat/multilingual-e5-small/resolve/main/onnx/model_qint8_avx512_vnni.onnx";
pub const E5_ONNX_SHA: &str = "dd476dd0c2514e9b9be83aeb3853fac0763e0bdf4a71645407587d77c48a2d88";
pub const E5_MODEL_FILE: &str = "model.onnx";
pub const E5_MODEL_ID: &str = "multilingual-e5-small:onnx:dd476dd0";

const TOKENIZER_JSON: &[u8] = include_bytes!("../assets/e5-tokenizer.json");
const CONFIG_JSON: &[u8] = include_bytes!("../assets/e5/config.json");
const SPECIAL_TOKENS_JSON: &[u8] = include_bytes!("../assets/e5/special_tokens_map.json");
const TOKENIZER_CONFIG_JSON: &[u8] = include_bytes!("../assets/e5/tokenizer_config.json");
const BATCH: usize = 32;

/// Downloads or imports the pinned model, verifying SHA-256 before the rename.
/// `source` is the offline import path; `None` uses the pinned HTTPS URL.
pub fn ensure_model(
    dir: &Path,
    source: Option<&Path>,
    mut progress: impl FnMut(u64, Option<u64>),
) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let path = dir.join(E5_MODEL_FILE);
    if path.exists() && sha256_file(&path)? == E5_ONNX_SHA {
        return Ok(path);
    }

    let part = dir.join(format!("{E5_MODEL_FILE}.part"));
    let _ = fs::remove_file(&part);
    match source {
        Some(source) => {
            if sha256_file(source)? != E5_ONNX_SHA {
                return Err(Error::Message(format!(
                    "model file {} does not match the pinned SHA-256",
                    source.display()
                )));
            }
            fs::copy(source, &part)?;
            let size = fs::metadata(&part)?.len();
            progress(size, Some(size));
        }
        None => download(&part, &mut progress)?,
    }

    let got = sha256_file(&part)?;
    if got != E5_ONNX_SHA {
        let _ = fs::remove_file(&part);
        return Err(Error::Message(format!(
            "model download failed the SHA-256 check ({got})"
        )));
    }
    fs::rename(&part, &path)?;
    Ok(path)
}

fn download(part: &Path, progress: &mut impl FnMut(u64, Option<u64>)) -> Result<()> {
    let mut response = ureq::get(E5_ONNX_URL)
        .call()
        .map_err(|e| Error::Message(format!("model download: {e}")))?;
    let total = response.body().content_length();
    let mut reader = response.body_mut().as_reader();
    let mut file = fs::File::create(part)?;
    let mut buffer = [0u8; 64 * 1024];
    let mut done = 0u64;
    loop {
        let read = reader.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        file.write_all(&buffer[..read])?;
        done += read as u64;
        progress(done, total);
    }
    file.sync_all()?;
    Ok(())
}

pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hasher
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

pub struct FastEmbedder {
    inner: Mutex<TextEmbedding>,
}

impl FastEmbedder {
    pub fn load(model_dir: &Path, threads: usize) -> Result<Self> {
        let onnx = fs::read(model_dir.join(E5_MODEL_FILE))?;
        let model = UserDefinedEmbeddingModel {
            // ponytail: the whole ONNX is read into RAM once; stream from the
            // file if load memory ever matters on low-end machines.
            onnx_file: onnx,
            external_initializers: Vec::new(),
            tokenizer_files: TokenizerFiles {
                tokenizer_file: TOKENIZER_JSON.to_vec(),
                config_file: CONFIG_JSON.to_vec(),
                special_tokens_map_file: SPECIAL_TOKENS_JSON.to_vec(),
                tokenizer_config_file: TOKENIZER_CONFIG_JSON.to_vec(),
            },
            pooling: Some(Pooling::Mean),
            quantization: Default::default(),
            output_key: None,
        };
        let inner = TextEmbedding::try_new_from_user_defined(
            model,
            InitOptionsUserDefined::new()
                .with_max_length(512)
                .with_intra_threads(threads.clamp(1, 8)),
        )
        .map_err(|e| Error::Message(format!("onnx: {e}")))?;
        Ok(Self {
            inner: Mutex::new(inner),
        })
    }

    fn embed(&self, texts: Vec<String>) -> Result<Vec<Vec<f32>>> {
        if texts.is_empty() {
            return Ok(Vec::new());
        }
        let mut model = self
            .inner
            .lock()
            .map_err(|_| Error::Message("embedder lock poisoned".into()))?;
        let mut vectors = model
            .embed(texts, Some(BATCH))
            .map_err(|e| Error::Message(format!("onnx: {e}")))?;
        for vector in &mut vectors {
            let norm = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
            if norm > 0.0 {
                for value in vector {
                    *value /= norm;
                }
            }
        }
        Ok(vectors)
    }
}

impl Embedder for FastEmbedder {
    fn model_id(&self) -> &str {
        E5_MODEL_ID
    }

    fn dim(&self) -> usize {
        384
    }

    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        self.embed(texts.iter().map(|text| format!("passage: {text}")).collect())
    }

    fn embed_query(&self, text: &str) -> Result<Vec<f32>> {
        Ok(self.embed(vec![format!("query: {text}")])?.pop().unwrap_or_default())
    }
}

/// Deterministic trigram embedding for tests and the fake eval gate. It has no
/// semantic power: it only makes identical words land in the same buckets.
pub struct FakeEmbedder {
    model: String,
    dim: usize,
}

impl FakeEmbedder {
    pub fn new() -> Self {
        Self {
            model: "fake:trigram:384".into(),
            dim: 384,
        }
    }

    fn vector(&self, text: &str) -> Vec<f32> {
        let mut vec = vec![0.0f32; self.dim];
        for word in text.split(|c: char| !c.is_alphanumeric()) {
            if word.is_empty() {
                continue;
            }
            let lower: Vec<char> = word.to_lowercase().chars().collect();
            let whole: String = lower.iter().collect();
            add(&mut vec, &whole, 1.0);
            if lower.len() >= 3 {
                for window in lower.windows(3) {
                    let trigram: String = window.iter().collect();
                    add(&mut vec, &trigram, 0.35);
                }
            }
        }
        let norm = vec.iter().map(|v| v * v).sum::<f32>().sqrt();
        if norm > 0.0 {
            for value in &mut vec {
                *value /= norm;
            }
        }
        vec
    }
}

impl Default for FakeEmbedder {
    fn default() -> Self {
        Self::new()
    }
}

impl Embedder for FakeEmbedder {
    fn model_id(&self) -> &str {
        &self.model
    }

    fn dim(&self) -> usize {
        self.dim
    }

    fn embed_passages(&self, texts: &[&str]) -> Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|text| self.vector(text)).collect())
    }
}

fn add(vec: &mut [f32], token: &str, weight: f32) {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in token.bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    vec[(hash as usize) % vec.len()] += weight;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_deterministic_and_normalized() {
        let embedder = FakeEmbedder::new();
        let a = embedder.embed_passages(&["the deploy waits"]).unwrap().pop().unwrap();
        let b = embedder.embed_passages(&["the deploy waits"]).unwrap().pop().unwrap();
        assert_eq!(a, b);
        let norm = a.iter().map(|v| v * v).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-5);
    }

    #[test]
    fn shares_more_with_similar_text() {
        let embedder = FakeEmbedder::new();
        let base = embedder.embed_passages(&["deploy health check script"]).unwrap().pop().unwrap();
        let near = embedder.embed_passages(&["health check deploy"]).unwrap().pop().unwrap();
        let far = embedder.embed_passages(&["tomato basil recipe"]).unwrap().pop().unwrap();
        let dot = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(x, y)| x * y).sum::<f32>();
        assert!(dot(&base, &near) > dot(&base, &far));
    }

    #[test]
    fn rejects_an_import_with_the_wrong_sha() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("model.onnx");
        fs::write(&source, b"not the model").unwrap();
        let err = ensure_model(&dir.path().join("models"), Some(&source), |_, _| {});
        assert!(err.is_err());
        assert!(!dir.path().join("models/model.onnx").exists());
        assert!(!dir.path().join("models/model.onnx.part").exists());
    }

    #[test]
    fn bundled_assets_match_the_supply_chain_pins() {
        assert_eq!(
            E5_MODEL_ID,
            format!("multilingual-e5-small:onnx:{}", &E5_ONNX_SHA[..8])
        );
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let pins: serde_json::Value =
            serde_json::from_reader(fs::File::open(root.join("fixtures/supply-chain.json")).unwrap())
                .unwrap();
        for (name, pin) in pins.as_object().unwrap() {
            let Some(path) = pin.get("path").and_then(|path| path.as_str()) else {
                continue;
            };
            let file = root.join(path);
            if !file.exists() {
                // Downloaded weights are absent on a fresh checkout.
                continue;
            }
            assert_eq!(
                sha256_file(&file).unwrap(),
                pin["sha256"].as_str().unwrap(),
                "{name} drifted from its pinned hash"
            );
        }
    }
}
