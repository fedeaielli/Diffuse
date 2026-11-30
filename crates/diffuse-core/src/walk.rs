use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use globset::{Glob, GlobSet, GlobSetBuilder};
use ignore::WalkBuilder;

use crate::error::{Error, Result};
use crate::model::FileKind;

pub struct Candidate {
    pub abs: PathBuf,
    pub rel: String,
    pub size: u64,
    pub mtime: i64,
    pub kind: FileKind,
}

#[derive(Debug, Clone)]
pub struct WalkOptions {
    pub max_text_bytes: u64,
    pub max_pdf_bytes: u64,
    pub excludes: Vec<String>,
}

const SKIP_DIRS: &[&str] = &[".git", "node_modules", "target", "dist", ".codex", ".opencode"];

/// Secrets must never enter the index: a hidden file or a private key could be
/// shipped to a cloud provider inside a prompt.
/// shortcut: exact filenames only, extend when a new secret format matters.
const DENY_NAMES: &[&str] = &[
    "id_rsa",
    "id_ed25519",
    "id_ecdsa",
    "id_dsa",
    "private_key.pem",
    "secrets.yaml",
    "credentials.json",
];

pub fn walk_project(root: &Path, opts: &WalkOptions) -> Result<Vec<Candidate>> {
    let excludes = exclude_set(opts)?;
    let mut out = Vec::new();
    let walker = WalkBuilder::new(root)
        .hidden(true)
        .follow_links(false)
        .require_git(false)
        .filter_entry(|entry| {
            let name = entry.file_name().to_string_lossy();
            !SKIP_DIRS.contains(&name.as_ref())
        })
        .build();

    for entry in walker {
        let entry = entry.map_err(|e| crate::error::Error::Message(e.to_string()))?;
        if !entry.file_type().is_some_and(|t| t.is_file()) {
            continue;
        }
        let abs = entry.path();
        let name = abs.file_name().unwrap_or_default().to_string_lossy();
        if DENY_NAMES.contains(&name.as_ref()) {
            continue;
        }
        let rel = abs
            .strip_prefix(root)
            .map_err(|_| crate::error::Error::PathEscape(abs.display().to_string()))?;
        let rel_str = rel.to_string_lossy().replace('\\', "/");
        if excludes.is_match(&rel_str) {
            continue;
        }
        let meta = entry.metadata().map_err(|e| crate::error::Error::Message(e.to_string()))?;
        let size = meta.len();
        let kind = FileKind::from_path(&rel_str);
        let limit = if kind == FileKind::Pdf {
            opts.max_pdf_bytes
        } else {
            opts.max_text_bytes
        };
        // ponytail: oversize files are dropped by the walker, not recorded as
        // skipped rows; add the rows when the tree needs to show them.
        if size > limit {
            continue;
        }
        // Milliseconds: a same-second edit of the same size must not be skipped.
        let mtime = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0);
        out.push(Candidate {
            abs: abs.to_path_buf(),
            rel: rel_str,
            size,
            mtime,
            kind,
        });
    }
    out.sort_by(|a, b| a.rel.cmp(&b.rel));
    Ok(out)
}

/// `vendor/` stays a folder exclusion; everything else is a real glob, so
/// `*.min.js` covers nested files too.
fn exclude_set(opts: &WalkOptions) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for raw in &opts.excludes {
        let pattern = raw.trim();
        if pattern.is_empty() {
            continue;
        }
        let pattern = if pattern.ends_with('/') {
            format!("{pattern}**")
        } else {
            pattern.to_string()
        };
        builder.add(
            Glob::new(&pattern)
                .map_err(|e| Error::Message(format!("exclude {pattern}: {e}")))?,
        );
    }
    builder
        .build()
        .map_err(|e| Error::Message(format!("exclude pattern: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> WalkOptions {
        WalkOptions {
            max_text_bytes: 1024,
            max_pdf_bytes: 2048,
            excludes: Vec::new(),
        }
    }

    #[test]
    fn skips_hidden_noise_dirs_and_oversize_files() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("note.md"), "hello").unwrap();
        std::fs::write(root.join(".env"), "SECRET=1").unwrap();
        std::fs::create_dir(root.join("node_modules")).unwrap();
        std::fs::write(root.join("node_modules/dep.js"), "x").unwrap();
        std::fs::create_dir(root.join("src")).unwrap();
        std::fs::write(root.join("src/main.rs"), "fn main() {}").unwrap();
        std::fs::write(root.join("big.txt"), "x".repeat(4096)).unwrap();
        std::fs::write(root.join("secrets.yaml"), "key: secret").unwrap();

        let files = walk_project(root, &opts()).unwrap();
        let names: Vec<&str> = files.iter().map(|f| f.rel.as_str()).collect();
        assert_eq!(names, vec!["note.md", "src/main.rs"]);
        assert_eq!(files[1].kind, FileKind::Code);
    }

    #[test]
    fn excludes_globs_and_folders() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join("keep.md"), "yes").unwrap();
        std::fs::write(root.join("app.min.js"), "no").unwrap();
        std::fs::create_dir(root.join("src")).unwrap();
        std::fs::write(root.join("src/lib.min.js"), "no").unwrap();
        std::fs::create_dir_all(root.join("vendor/deep")).unwrap();
        std::fs::write(root.join("vendor/deep/x.txt"), "no").unwrap();

        let mut options = opts();
        options.excludes = vec!["*.min.js".into(), "vendor/".into()];
        let files = walk_project(root, &options).unwrap();
        let names: Vec<&str> = files.iter().map(|f| f.rel.as_str()).collect();
        assert_eq!(names, vec!["keep.md"]);
    }

    #[test]
    fn honours_gitignore_without_a_repository() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::write(root.join(".gitignore"), "ignored.md\n").unwrap();
        std::fs::write(root.join("ignored.md"), "no").unwrap();
        std::fs::write(root.join("kept.md"), "yes").unwrap();
        let files = walk_project(root, &opts()).unwrap();
        let names: Vec<&str> = files.iter().map(|f| f.rel.as_str()).collect();
        assert_eq!(names, vec!["kept.md"]);
    }
}
