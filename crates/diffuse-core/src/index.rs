use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::chunk::{chunk_pages, chunk_text, ChunkOptions};
use crate::db::{Db, Ingest};
use crate::embed::Embedder;
use crate::error::Result;
use crate::model::{FileKind, FileStatus, IndexProgress, IndexReport, Project};
use crate::parse::links::wiki_links;
use crate::parse::text::parse_bytes;
use crate::parse::{self, Parsed};
use crate::walk::{walk_project, WalkOptions};

#[derive(Debug, Clone)]
pub struct IndexOptions {
    pub walk: WalkOptions,
    pub chunks: ChunkOptions,
}

impl Default for IndexOptions {
    fn default() -> Self {
        Self {
            walk: WalkOptions {
                max_text_bytes: 2 * 1024 * 1024,
                max_pdf_bytes: 100 * 1024 * 1024,
                excludes: Vec::new(),
            },
            chunks: ChunkOptions::default(),
        }
    }
}

/// Indexes one project. A per-file error never stops the run; cancellation
/// leaves the already committed files intact and skips pruning.
pub fn index_project(
    db: &mut Db,
    project: &Project,
    embedder: &dyn Embedder,
    opts: &IndexOptions,
    cancel: &AtomicBool,
    mut progress: impl FnMut(IndexProgress),
) -> Result<IndexReport> {
    let root = Path::new(&project.path).canonicalize()?;
    db.set_project_status(project.id, "indexing")?;

    let candidates = walk_project(&root, &opts.walk)?;
    let total = candidates.len();
    let mut report = IndexReport {
        files_seen: total,
        ..Default::default()
    };
    let mut keep: Vec<String> = Vec::with_capacity(total);
    // Links are resolved after the whole project is ingested: a note can point
    // at a file that the walker reaches later.
    let mut links: Vec<(String, Vec<String>)> = Vec::new();
    // size+mtime says the bytes are the same, not that the vectors are: after a
    // model switch the stored ones are unusable, so nothing may be skipped.
    let model_changed = db
        .embedding_models(project.id)?
        .iter()
        .any(|model| model != embedder.model_id());

    for (index, candidate) in candidates.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            report.cancelled = true;
            break;
        }
        progress(IndexProgress {
            done: index,
            total,
            file: candidate.rel.clone(),
        });

        let bytes = std::fs::read(&candidate.abs)?;
        let hash = blake3::hash(&bytes).to_hex().to_string();
        if let Some(meta) = db.file_meta(project.id, &candidate.rel)? {
            // A stored error is not a finished index: try it again even when
            // the file signature did not change. Size and mtime can be copied
            // with the file, so the hash is the only real skip test.
            if !model_changed
                && meta.status != "error"
                && meta.hash == hash
                && meta.size == candidate.size
                && meta.mtime == candidate.mtime
            {
                if candidate.kind == FileKind::Markdown {
                    links.push((candidate.rel.clone(), wiki_links(&String::from_utf8_lossy(&bytes))));
                }
                report.files_skipped += 1;
                keep.push(candidate.rel.clone());
                continue;
            }
        }
        let parsed = if candidate.kind == FileKind::Pdf {
            parse::parse(&candidate.abs, candidate.kind)
        } else {
            match parse_bytes(&bytes) {
                Ok(Some(doc)) => Ok(Parsed::Document(doc)),
                Ok(None) => Ok(Parsed::NoText),
                Err(e) => Err(e),
            }
        };

        match parsed {
            Err(e) => {
                db.ingest_file(
                    project.id,
                    Ingest {
                        rel_path: &candidate.rel,
                        hash: &hash,
                        size: candidate.size,
                        mtime: candidate.mtime,
                        kind: candidate.kind,
                        status: FileStatus::Error,
                        error: Some(&e.to_string()),
                        chunks: &[],
                        vectors: Vec::new(),
                        model: embedder.model_id(),
                        dim: embedder.dim(),
                    },
                )?;
                report.files_failed += 1;
                keep.push(candidate.rel.clone());
            }
            Ok(Parsed::Unsupported) => {
                db.ingest_file(
                    project.id,
                    Ingest {
                        rel_path: &candidate.rel,
                        hash: &hash,
                        size: candidate.size,
                        mtime: candidate.mtime,
                        kind: candidate.kind,
                        status: FileStatus::Skipped,
                        error: None,
                        chunks: &[],
                        vectors: Vec::new(),
                        model: embedder.model_id(),
                        dim: embedder.dim(),
                    },
                )?;
                report.files_skipped += 1;
                keep.push(candidate.rel.clone());
            }
            Ok(Parsed::NoText) => {
                db.ingest_file(
                    project.id,
                    Ingest {
                        rel_path: &candidate.rel,
                        hash: &hash,
                        size: candidate.size,
                        mtime: candidate.mtime,
                        kind: candidate.kind,
                        status: FileStatus::NoText,
                        error: None,
                        chunks: &[],
                        vectors: Vec::new(),
                        model: embedder.model_id(),
                        dim: embedder.dim(),
                    },
                )?;
                report.files_skipped += 1;
                keep.push(candidate.rel.clone());
            }
            Ok(Parsed::Document(document)) => {
                let chunks = if document.pages.is_empty() {
                    chunk_text(&document.text, opts.chunks)?
                } else {
                    chunk_pages(&document.pages, opts.chunks)?
                };
                if chunks.is_empty() {
                    db.ingest_file(
                        project.id,
                        Ingest {
                            rel_path: &candidate.rel,
                            hash: &hash,
                            size: candidate.size,
                            mtime: candidate.mtime,
                            kind: candidate.kind,
                            status: FileStatus::NoText,
                            error: None,
                            chunks: &[],
                            vectors: Vec::new(),
                            model: embedder.model_id(),
                            dim: embedder.dim(),
                        },
                    )?;
                    report.files_skipped += 1;
                    keep.push(candidate.rel.clone());
                    continue;
                }
                if cancel.load(Ordering::Relaxed) {
                    report.cancelled = true;
                    break;
                }
                let texts: Vec<&str> = chunks.iter().map(|c| c.text.as_str()).collect();
                let vectors = embedder.embed_passages(&texts)?;
                if cancel.load(Ordering::Relaxed) {
                    report.cancelled = true;
                    break;
                }
                report.chunks += chunks.len();
                report.files_indexed += 1;
                keep.push(candidate.rel.clone());
                db.ingest_file(
                    project.id,
                    Ingest {
                        rel_path: &candidate.rel,
                        hash: &hash,
                        size: candidate.size,
                        mtime: candidate.mtime,
                        kind: candidate.kind,
                        status: FileStatus::Indexed,
                        error: None,
                        chunks: &chunks,
                        vectors,
                        model: embedder.model_id(),
                        dim: embedder.dim(),
                    },
                )?;
                if candidate.kind == FileKind::Markdown {
                    links.push((candidate.rel.clone(), wiki_links(&document.text)));
                }
            }
        }
    }

    if !report.cancelled {
        for (rel, targets) in &links {
            db.set_links(project.id, rel, targets)?;
        }
        report.files_skipped += db.prune_files(project.id, &keep)?;
    }
    progress(IndexProgress {
        done: report.files_seen,
        total,
        file: String::new(),
    });
    db.set_project_status(project.id, "idle")?;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embed::FakeEmbedder;
    use std::fs::{FileTimes, OpenOptions};
    use std::time::{Duration, UNIX_EPOCH};

    #[test]
    fn indexes_skips_and_prunes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("a.md"), "# Deploy\n\nThe health check waits.\n").unwrap();
        std::fs::write(root.join("b.md"), "Grocery list: basil, tomato.\n").unwrap();

        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let path = root.canonicalize().unwrap();
        let project = db.add_project(&path, "demo").unwrap();
        let embedder = FakeEmbedder::new();
        let cancel = AtomicBool::new(false);
        let opts = IndexOptions::default();

        let first = index_project(&mut db, &project, &embedder, &opts, &cancel, |_| {}).unwrap();
        assert_eq!(first.files_indexed, 2);
        assert!(first.chunks >= 2);
        assert!(db.generation(project.id).unwrap() > 0);

        let generation = db.generation(project.id).unwrap();
        let second = index_project(&mut db, &project, &embedder, &opts, &cancel, |_| {}).unwrap();
        assert_eq!(second.files_indexed, 0);
        assert_eq!(second.files_skipped, 2);
        assert_eq!(db.generation(project.id).unwrap(), generation);

        std::fs::remove_file(root.join("b.md")).unwrap();
        let third = index_project(&mut db, &project, &embedder, &opts, &cancel, |_| {}).unwrap();
        assert_eq!(third.files_skipped, 2);
        assert_eq!(db.chunk_count(project.id).unwrap(), 1);
    }

    #[test]
    fn indexes_wiki_links_between_markdown_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("a.md"), "See [[b]].\n").unwrap();
        std::fs::write(root.join("b.md"), "A target.\n").unwrap();

        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let path = root.canonicalize().unwrap();
        let project = db.add_project(&path, "demo").unwrap();
        let cancel = AtomicBool::new(false);
        index_project(
            &mut db,
            &project,
            &FakeEmbedder::new(),
            &IndexOptions::default(),
            &cancel,
            |_| {},
        )
        .unwrap();
        let edges = db.link_edges(project.id).unwrap();
        assert_eq!(edges, vec![("a.md".to_string(), "b.md".to_string())]);

        std::fs::write(root.join("a.md"), "No links now.\n").unwrap();
        index_project(
            &mut db,
            &project,
            &FakeEmbedder::new(),
            &IndexOptions::default(),
            &cancel,
            |_| {},
        )
        .unwrap();
        assert!(db.link_edges(project.id).unwrap().is_empty());
    }

    #[test]
    fn a_same_second_same_size_edit_is_reindexed() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir(&root).unwrap();
        let file = root.join("a.md");
        std::fs::write(&file, "cat").unwrap();
        let base = UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        OpenOptions::new()
            .write(true)
            .open(&file)
            .unwrap()
            .set_times(FileTimes::new().set_modified(base + Duration::from_millis(100)))
            .unwrap();

        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let project = db.add_project(&root.canonicalize().unwrap(), "demo").unwrap();
        let opts = IndexOptions::default();
        let first = index_project(
            &mut db,
            &project,
            &FakeEmbedder::new(),
            &opts,
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        assert_eq!(first.files_indexed, 1);

        std::fs::write(&file, "dog").unwrap();
        OpenOptions::new()
            .write(true)
            .open(&file)
            .unwrap()
            .set_times(FileTimes::new().set_modified(base + Duration::from_millis(101)))
            .unwrap();
        let second = index_project(
            &mut db,
            &project,
            &FakeEmbedder::new(),
            &opts,
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        assert_eq!(second.files_indexed, 1);
    }

    #[test]
    fn a_same_signature_edit_is_reindexed_when_the_hash_changes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir(&root).unwrap();
        let file = root.join("a.md");
        std::fs::write(&file, "cat").unwrap();

        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let project = db.add_project(&root.canonicalize().unwrap(), "demo").unwrap();
        let embedder = FakeEmbedder::new();
        let opts = IndexOptions::default();
        index_project(&mut db, &project, &embedder, &opts, &AtomicBool::new(false), |_| {}).unwrap();
        let mtime = db.file_meta(project.id, "a.md").unwrap().unwrap().mtime;

        std::fs::write(&file, "dog").unwrap();
        OpenOptions::new()
            .write(true)
            .open(&file)
            .unwrap()
            .set_times(FileTimes::new().set_modified(UNIX_EPOCH + Duration::from_millis(mtime as u64)))
            .unwrap();

        let second = index_project(&mut db, &project, &embedder, &opts, &AtomicBool::new(false), |_| {}).unwrap();
        assert_eq!(second.files_indexed, 1);
        assert_eq!(second.files_skipped, 0);
    }

    #[test]
    fn a_failed_file_is_retried_on_the_next_run() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("a.md"), "text").unwrap();

        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let project = db.add_project(&root.canonicalize().unwrap(), "demo").unwrap();
        let embedder = FakeEmbedder::new();
        let opts = IndexOptions::default();
        index_project(&mut db, &project, &embedder, &opts, &AtomicBool::new(false), |_| {}).unwrap();

        let meta = db.file_meta(project.id, "a.md").unwrap().unwrap();
        db.ingest_file(
            project.id,
            Ingest {
                rel_path: "a.md",
                hash: &meta.hash,
                size: meta.size,
                mtime: meta.mtime,
                kind: FileKind::Markdown,
                status: FileStatus::Error,
                error: Some("transient"),
                chunks: &[],
                vectors: Vec::new(),
                model: embedder.model_id(),
                dim: embedder.dim(),
            },
        )
        .unwrap();

        let second = index_project(&mut db, &project, &embedder, &opts, &AtomicBool::new(false), |_| {}).unwrap();
        assert_eq!(second.files_indexed, 1);
        assert_eq!(second.files_skipped, 0);
    }

    struct OtherModel(FakeEmbedder);

    impl crate::embed::Embedder for OtherModel {
        fn model_id(&self) -> &str {
            "fake:other:384"
        }
        fn dim(&self) -> usize {
            self.0.dim()
        }
        fn embed_passages(&self, texts: &[&str]) -> crate::error::Result<Vec<Vec<f32>>> {
            self.0.embed_passages(texts)
        }
    }

    #[test]
    fn a_new_embedding_model_reindexes_every_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("a.md"), "# Deploy\n\nThe health check waits.\n").unwrap();

        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let project = db.add_project(&root.canonicalize().unwrap(), "demo").unwrap();
        let first = FakeEmbedder::new();
        let cancel = AtomicBool::new(false);
        let opts = IndexOptions::default();
        index_project(&mut db, &project, &first, &opts, &cancel, |_| {}).unwrap();

        let second = index_project(
            &mut db,
            &project,
            &OtherModel(FakeEmbedder::new()),
            &opts,
            &cancel,
            |_| {},
        )
        .unwrap();
        assert_eq!(second.files_indexed, 1);
        assert_eq!(second.files_skipped, 0);
        assert!(!db.vector_rows(project.id, "fake:other:384", 384).unwrap().is_empty());
        assert!(db.vector_rows(project.id, first.model_id(), 384).unwrap().is_empty());
    }

    #[test]
    fn indexes_pdfs_with_page_locators() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir(&root).unwrap();
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/pdf");
        for name in ["report.pdf", "blank.pdf"] {
            std::fs::copy(fixtures.join(name), root.join(name)).unwrap();
        }

        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let project = db.add_project(&root.canonicalize().unwrap(), "demo").unwrap();
        let embedder = FakeEmbedder::new();
        let report = index_project(
            &mut db,
            &project,
            &embedder,
            &IndexOptions::default(),
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        assert_eq!(report.files_indexed, 2);
        assert_eq!(report.files_failed, 0);

        let rows = db.vector_rows(project.id, embedder.model_id(), embedder.dim()).unwrap();
        assert!(rows.iter().all(|row| row.hit.locator.starts_with("p. ")));
        let blank = rows.iter().find(|row| row.hit.rel_path == "blank.pdf").unwrap();
        assert_eq!(blank.hit.locator, "p. 2–2");
    }

    #[test]
    fn cancel_commits_nothing_new() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("project");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(root.join("a.md"), "text").unwrap();
        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let project = db.add_project(&root.canonicalize().unwrap(), "demo").unwrap();
        let cancel = AtomicBool::new(true);
        let report = index_project(
            &mut db,
            &project,
            &FakeEmbedder::new(),
            &IndexOptions::default(),
            &cancel,
            |_| {},
        )
        .unwrap();
        assert!(report.cancelled);
        assert_eq!(report.files_indexed, 0);
        assert_eq!(db.chunk_count(project.id).unwrap(), 0);
    }
}
