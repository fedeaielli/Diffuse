use std::path::Path;

use crate::error::Result;
use crate::model::RawDocument;

/// Reads a text-like file. NUL bytes mean binary: skipped, never lossily
/// mangled into the index.
pub fn parse_text(path: &Path) -> Result<Option<RawDocument>> {
    parse_bytes(&std::fs::read(path)?)
}

pub fn parse_bytes(bytes: &[u8]) -> Result<Option<RawDocument>> {
    if bytes.contains(&0) {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(bytes).into_owned();
    if text.trim().is_empty() {
        return Ok(None);
    }
    Ok(Some(RawDocument::text_only(text)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_binary_after_the_first_chunk() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("late-binary.txt");
        let mut bytes = vec![b'a'; 10_000];
        bytes.push(0);
        std::fs::write(&path, bytes).unwrap();
        assert!(parse_text(&path).unwrap().is_none());
    }

    #[test]
    fn reads_utf8_lossy_and_rejects_binary() {
        let dir = tempfile::tempdir().unwrap();
        let text = dir.path().join("note.md");
        std::fs::write(&text, "città\nseconda riga\n").unwrap();
        let doc = parse_text(&text).unwrap().unwrap();
        assert!(doc.text.starts_with("città"));

        let binary = dir.path().join("blob.txt");
        std::fs::write(&binary, [0u8, 1, 2, 3]).unwrap();
        assert!(parse_text(&binary).unwrap().is_none());

        let empty = dir.path().join("empty.txt");
        std::fs::write(&empty, "   \n").unwrap();
        assert!(parse_text(&empty).unwrap().is_none());
    }
}
