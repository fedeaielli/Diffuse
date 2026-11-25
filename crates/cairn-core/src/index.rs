use crate::chunk::Chunker;
use crate::db::Db;
use crate::embed::{EmbedError, Embedder};
use crate::links;
use crate::model::{Chunk, FileKind};
use std::path::Path;
use std::time::Instant;

#[derive(Debug, thiserror::Error)]
pub enum IndexError {
    #[error("db: {0}")]
    Db(#[from] crate::db::DbError),
    #[error("embed: {0}")]
    Embed(#[from] EmbedError),
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("exclude pattern: {0}")]
    Pattern(String),
}

pub type Result<T> = std::result::Result<T, IndexError>;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum IndexEvent {
    File { rel_path: String, status: String },
}

#[derive(Debug, Clone, Default, serde::Serialize)]
pub struct IndexStats {
    pub scanned: usize,
    pub indexed: usize,
    pub skipped: usize,
    pub no_text: usize,
    pub errors: usize,
    pub chunks: usize,
    pub elapsed_ms: u128,
    /// Stopped by the caller. Written rows are kept: they are hash-checked on
    /// the next run, so indexing resumes instead of restarting.
    pub cancelled: bool,
}

struct Pending {
    rel: String,
    hash: String,
    size: i64,
    mtime: i64,
    kind: FileKind,
    parser: String,
    text: String,
    chunks: Vec<Chunk>,
    project_id: i64,
}

const EMBED_BATCH: usize = 512;

/// Index-time knobs that come from the user's settings.
#[derive(Debug, Clone)]
pub struct IndexOptions {
    pub max_file_size_mb: u64,
    /// Gitignore-style patterns; a match is skipped, never parsed.
    pub exclude: Vec<String>,
    /// Images are indexed only when the caller passes a consented provider.
    /// `None` keeps the old behaviour: listed as skipped, never uploaded.
    pub vision: Option<crate::vision::VisionOptions>,
}

impl Default for IndexOptions {
    fn default() -> Self {
        Self {
            max_file_size_mb: 50,
            exclude: Vec::new(),
            vision: None,
        }
    }
}

pub fn index_project(
    db: &Db,
    root: &Path,
    chunker: &Chunker,
    embedder: &dyn Embedder,
    progress: impl Fn(IndexEvent),
) -> Result<IndexStats> {
    index_project_cancellable(db, root, chunker, embedder, progress, || false)
}

/// Same as `index_project`, but checks `cancelled` between files. A cancelled
/// run keeps already written rows (hash-checked next time) and skips orphan
/// cleanup so a partial pass never deletes files still on disk.
pub fn index_project_cancellable(
    db: &Db,
    root: &Path,
    chunker: &Chunker,
    embedder: &dyn Embedder,
    progress: impl Fn(IndexEvent),
    cancelled: impl Fn() -> bool,
) -> Result<IndexStats> {
    index_project_with(
        db,
        root,
        chunker,
        embedder,
        &IndexOptions::default(),
        progress,
        cancelled,
    )
}

pub fn index_project_with(
    db: &Db,
    root: &Path,
    chunker: &Chunker,
    embedder: &dyn Embedder,
    options: &IndexOptions,
    progress: impl Fn(IndexEvent),
    cancelled: impl Fn() -> bool,
) -> Result<IndexStats> {
    let started = Instant::now();
    let project_id = db.ensure_project(root)?;
    let mut stats = IndexStats::default();
    let mut keep = Vec::new();
    let mut pending: Vec<Pending> = Vec::new();
    let mut pending_chunks = 0usize;

    let mut builder = ignore::WalkBuilder::new(root);
    builder
        .hidden(true)
        .git_ignore(true)
        .git_global(true)
        .git_exclude(true)
        .follow_links(false);
    if !options.exclude.is_empty() {
        let mut overrides = ignore::overrides::OverrideBuilder::new(root);
        for pattern in &options.exclude {
            overrides
                .add(&format!("!{pattern}"))
                .map_err(|e| IndexError::Pattern(e.to_string()))?;
        }
        builder.overrides(
            overrides
                .build()
                .map_err(|e| IndexError::Pattern(e.to_string()))?,
        );
    }
    let walker = builder.build();
    let max_bytes = options.max_file_size_mb.saturating_mul(1024 * 1024);

    for entry in walker {
        if cancelled() {
            flush(db, embedder, &mut pending, &mut stats, &mut keep, &progress)?;
            stats.cancelled = true;
            stats.elapsed_ms = started.elapsed().as_millis();
            return Ok(stats);
        }
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        stats.scanned += 1;
        let abs = entry.path();
        let rel = match abs.strip_prefix(root) {
            Ok(p) => p.to_string_lossy().replace('\\', "/"),
            Err(_) => continue,
        };
        let size = entry.metadata().map(|m| m.len()).unwrap_or(0);
        if size > max_bytes {
            stats.skipped += 1;
            continue;
        }
        let kind = crate::parse::kind_for(abs);
        if kind == FileKind::Other || (kind == FileKind::Image && options.vision.is_none()) {
            // Images without consent stay listed as skipped, never uploaded.
            stats.skipped += 1;
            progress(IndexEvent::File {
                rel_path: rel,
                status: "skipped".into(),
            });
            continue;
        }

        let bytes = std::fs::read(abs)?;
        let hash = blake3::hash(&bytes).to_hex().to_string();
        let mtime = abs
            .metadata()?
            .modified()?
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let parser = match (&options.vision, kind) {
            (Some(vision), FileKind::Image) => format!("vision:v1:{}", vision.provider.model),
            _ => parser_version(kind).to_string(),
        };
        let previous = db.file(project_id, &rel)?;
        if previous
            .as_ref()
            .is_some_and(|f| f.hash == hash && f.parser == parser)
        {
            keep.push(previous.unwrap().id);
            stats.skipped += 1;
            continue;
        }

        let parsed = match (&options.vision, kind) {
            (Some(vision), FileKind::Image) => match crate::vision::describe_file(
                &vision.provider,
                abs,
                vision,
            ) {
                Ok(text) => Ok(crate::model::RawDocument::new(rel.clone(), kind, text)),
                Err(e) => Err(e.to_string()),
            },
            _ => crate::parse::parse(&rel, abs).map_err(|e| e.to_string()),
        };
        let doc = match parsed {
            Ok(doc) => doc,
            Err(e) => {
                stats.errors += 1;
                db.upsert_file(
                    project_id, &rel, &hash, size as i64, mtime, kind.as_str(), &parser,
                    "error", Some(&e),
                )?;
                progress(IndexEvent::File {
                    rel_path: rel,
                    status: "error".into(),
                });
                continue;
            }
        };
        let chunks = match chunker.chunk(&doc) {
            Ok(c) => c,
            Err(e) => {
                stats.errors += 1;
                db.upsert_file(
                    project_id, &rel, &hash, size as i64, mtime, kind.as_str(), &parser,
                    "error", Some(&format!("{e}")),
                )?;
                continue;
            }
        };
        if chunks.is_empty() {
            stats.no_text += 1;
            let file_id = db.upsert_file(
                project_id, &rel, &hash, size as i64, mtime, kind.as_str(), &parser,
                "no_text", Some("no extractable text (OCR is v1.1)"),
            )?;
            db.clear_content(file_id)?;
            keep.push(file_id);
            progress(IndexEvent::File {
                rel_path: rel,
                status: "no_text".into(),
            });
            continue;
        }

        pending_chunks += chunks.len();
        pending.push(Pending {
            rel,
            hash,
            size: size as i64,
            mtime,
            kind,
            parser,
            text: doc.text,
            chunks,
            project_id,
        });
        if pending_chunks >= EMBED_BATCH {
            flush(db, embedder, &mut pending, &mut stats, &mut keep, &progress)?;
            pending_chunks = 0;
        }
    }

    if cancelled() {
        flush(db, embedder, &mut pending, &mut stats, &mut keep, &progress)?;
        stats.cancelled = true;
        stats.elapsed_ms = started.elapsed().as_millis();
        return Ok(stats);
    }
    flush(db, embedder, &mut pending, &mut stats, &mut keep, &progress)?;
    db.resolve_edges(project_id)?;
    db.delete_files(&db.orphan_file_ids(project_id, &keep)?)?;
    db.bump_generation(project_id)?;
    stats.elapsed_ms = started.elapsed().as_millis();
    Ok(stats)
}

#[allow(clippy::too_many_arguments)]
fn flush(
    db: &Db,
    embedder: &dyn Embedder,
    pending: &mut Vec<Pending>,
    stats: &mut IndexStats,
    keep: &mut Vec<i64>,
    progress: &impl Fn(IndexEvent),
) -> Result<()> {
    if pending.is_empty() {
        return Ok(());
    }
    let texts: Vec<String> = pending
        .iter()
        .flat_map(|p| p.chunks.iter().map(|c| c.text.clone()))
        .collect();
    let vectors = embedder.embed(&texts, false)?;
    let mut cursor = 0;
    for item in pending.drain(..) {
        let n = item.chunks.len();
        let file_id = db.upsert_file(
            item.project_id,
            &item.rel,
            &item.hash,
            item.size,
            item.mtime,
            item.kind.as_str(),
            &item.parser,
            "indexed",
            None,
        )?;
        db.replace_content(
            file_id,
            &item.chunks,
            &vectors[cursor..cursor + n],
            embedder.model_id(),
            embedder.dim(),
        )?;
        cursor += n;

        let mut edges = links::extract(&item.text, item.kind);
        for edge in &mut edges {
            edge.src_path = item.rel.clone();
        }
        db.set_edges(item.project_id, file_id, &edges)?;
        keep.push(file_id);
        stats.indexed += 1;
        stats.chunks += n;
        progress(IndexEvent::File {
            rel_path: item.rel,
            status: "indexed".into(),
        });
    }
    Ok(())
}

fn parser_version(kind: FileKind) -> &'static str {
    match kind {
        FileKind::Pdf => "pdf-extract-pages:v1",
        FileKind::Docx | FileKind::Odt => "zip-xml:v1",
        FileKind::Epub => "epub:v1",
        FileKind::Html => "html2text:v1",
        _ => "text:v1",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embed::FakeEmbedder;
    use std::fs;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn tiny_chunker() -> Chunker {
        let words = "riga fattura elettronica ciao mondo 0 1 2 3 4 5 6 7 8 9";
        let mut vocab = ahash::AHashMap::new();
        vocab.insert("[UNK]".to_string(), 0u32);
        for (i, word) in words.split_whitespace().enumerate() {
            vocab.insert(word.to_string(), i as u32 + 1);
        }
        let model = tokenizers::models::wordlevel::WordLevel::builder()
            .vocab(vocab)
            .unk_token("[UNK]".into())
            .build()
            .unwrap();
        let mut tokenizer = tokenizers::Tokenizer::new(model);
        tokenizer.with_pre_tokenizer(Some(
            tokenizers::pre_tokenizers::whitespace::Whitespace::default(),
        ));
        Chunker::from_tokenizer(tokenizer, 8)
    }

    #[test]
    fn empty_project_indexes_zero_files() {
        let dir = std::env::temp_dir().join(format!("cairn-empty-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = Db::in_memory().unwrap();
        let stats = index_project(&db, &dir, &tiny_chunker(), &FakeEmbedder::new(), |_| {}).unwrap();
        assert_eq!(stats.scanned, 0);
        assert_eq!(stats.chunks, 0);
        assert_eq!(db.chunk_count(1).unwrap(), 0);
        std::fs::remove_dir(&dir).unwrap();
    }

    #[cfg(unix)]
    #[test]
    fn symlinks_outside_the_project_are_never_indexed() {
        let dir = std::env::temp_dir().join(format!("cairn-symlink-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        std::os::unix::fs::symlink("/etc/passwd", dir.join("escape.md")).unwrap();
        let db = Db::in_memory().unwrap();
        let stats = index_project(&db, &dir, &tiny_chunker(), &FakeEmbedder::new(), |_| {}).unwrap();
        assert_eq!(stats.scanned, 0);
        assert_eq!(stats.chunks, 0);
        assert!(db.files(1).unwrap().is_empty());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn images_index_only_with_vision_consent() {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::net::TcpListener;

        let dir = std::env::temp_dir().join(format!("cairn-vision-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let image = image::RgbImage::from_pixel(2, 2, image::Rgb([10, 20, 30]));
        image
            .save_with_format(dir.join("foto.png"), image::ImageFormat::Png)
            .unwrap();

        let db = Db::in_memory().unwrap();
        let embedder = FakeEmbedder::new();
        let stats = index_project(&db, &dir, &tiny_chunker(), &embedder, |_| {}).unwrap();
        assert_eq!((stats.indexed, stats.skipped), (0, 1));
        assert_eq!(db.chunk_count(1).unwrap(), 0);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut length = 0usize;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap() == 0 {
                    break;
                }
                if let Some(rest) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = rest.trim().parse().unwrap_or(0);
                }
                if line == "\r\n" {
                    break;
                }
            }
            let mut body = vec![0u8; length];
            reader.read_exact(&mut body).unwrap();
            assert!(String::from_utf8_lossy(&body).contains("data:image/png;base64,"));
            let response =
                r#"{"choices":[{"message":{"content":"fattura elettronica da OCR"}}]}"#;
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                response.len(),
                response
            );
        });
        let provider = crate::chat::Provider {
            base_url: format!("http://{addr}/v1"),
            model: "vision-test".into(),
            api_key: None,
        };
        let options = IndexOptions {
            vision: Some(crate::vision::VisionOptions::new(provider, 5)),
            ..Default::default()
        };
        let stats = index_project_with(
            &db,
            &dir,
            &tiny_chunker(),
            &embedder,
            &options,
            |_| {},
            || false,
        )
        .unwrap();
        server.join().unwrap();
        assert_eq!((stats.indexed, stats.errors), (1, 0));
        assert!(db.chunk_count(1).unwrap() > 0);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn cancelling_keeps_written_rows_and_skips_cleanup() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/eval/corpus/docs");
        let db = Db::in_memory().unwrap();
        let calls = AtomicUsize::new(0);
        let stats = index_project_cancellable(
            &db,
            &root,
            &tiny_chunker(),
            &FakeEmbedder::new(),
            |_| {},
            || calls.fetch_add(1, Ordering::Relaxed) >= 3,
        )
        .unwrap();
        assert!(stats.cancelled);
        assert!(stats.chunks > 0);
        assert_eq!(db.chunk_count(1).unwrap(), stats.chunks as i64);
    }
}
