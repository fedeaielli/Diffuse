use std::path::Path;
use std::sync::{Mutex, OnceLock};

use pdfium_render::prelude::Pdfium;

use crate::error::{Error, Result};
use crate::model::{Page, RawDocument};
use crate::parse::Parsed;

/// The bundled library is extracted to the user cache on first use and
/// verified against the SHA pinned by `pdfium-bundled`. Binding it once keeps
/// a 3k-file project from paying the load cost per PDF.
static PDFIUM: OnceLock<Pdfium> = OnceLock::new();
/// pdfium-render's own global bindings refuse a second initialization, so two
/// parsers racing on first use would fail. The lock makes the bind happen once.
static BIND: Mutex<()> = Mutex::new(());

fn pdfium() -> Result<&'static Pdfium> {
    if let Some(pdfium) = PDFIUM.get() {
        return Ok(pdfium);
    }
    let _guard = BIND.lock().map_err(|_| Error::Message("pdfium lock poisoned".into()))?;
    if let Some(pdfium) = PDFIUM.get() {
        return Ok(pdfium);
    }
    let pdfium = pdfium_bundled::bind_bundled()
        .map_err(|e| Error::Message(format!("pdfium: {e}")))?;
    Ok(PDFIUM.get_or_init(|| pdfium))
}

pub fn parse_pdf(path: &Path) -> Result<Parsed> {
    parse_pdf_limited(path, None)
}

/// `limit` stops after enough text for a preview; the full index passes None.
pub fn parse_pdf_limited(path: &Path, limit: Option<usize>) -> Result<Parsed> {
    let pdfium = pdfium()?;
    let document = pdfium
        .load_pdf_from_file(path, None)
        .map_err(|e| Error::Message(format!("pdf {}: {e}", path.display())))?;

    let mut pages = Vec::with_capacity(document.pages().len() as usize);
    let mut bytes = 0;
    for (index, page) in document.pages().iter().enumerate() {
        let text = page
            .text()
            .map_err(|e| Error::Message(format!("pdf {} p.{}: {e}", path.display(), index + 1)))?
            .to_string();
        bytes += text.len();
        // Blank pages stay in the list: dropping them would shift every later
        // page index in the citations.
        pages.push(Page {
            number: index as i64 + 1,
            text,
        });
        if limit.is_some_and(|limit| bytes >= limit) {
            break;
        }
    }

    let text = pages
        .iter()
        .map(|page| page.text.as_str())
        .collect::<Vec<_>>()
        .join("\n\n");
    if text.trim().is_empty() {
        return Ok(Parsed::NoText);
    }
    Ok(Parsed::Document(RawDocument { text, pages }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/pdf")
            .join(name)
    }

    #[test]
    fn keeps_page_numbers_with_a_blank_first_page() {
        let parsed = parse_pdf(&fixture("blank.pdf")).unwrap();
        let Parsed::Document(document) = parsed else {
            panic!("expected a document");
        };
        assert_eq!(document.pages.len(), 2);
        assert!(document.pages[0].text.trim().is_empty());
        assert!(document.pages[1].text.trim().len() > 10);
        assert_eq!(document.pages[1].number, 2);
    }

    #[test]
    fn reads_a_text_pdf() {
        let parsed = parse_pdf(&fixture("report.pdf")).unwrap();
        let Parsed::Document(document) = parsed else {
            panic!("expected a document");
        };
        assert!(!document.text.trim().is_empty());
        assert!(!document.pages.is_empty());
    }

    #[test]
    fn a_preview_stops_after_the_limit() {
        let Parsed::Document(full) = parse_pdf(&fixture("report.pdf")).unwrap() else {
            panic!("expected a document");
        };
        assert!(full.pages.len() > 1);

        let Parsed::Document(limited) =
            parse_pdf_limited(&fixture("report.pdf"), Some(1)).unwrap()
        else {
            panic!("expected a document");
        };
        assert_eq!(limited.pages.len(), 1);
    }

    #[test]
    fn an_empty_page_is_no_text_and_a_broken_file_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let empty = dir.path().join("empty.pdf");
        let body = "%PDF-1.4\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n\
                    2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n\
                    3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 612 792]>>endobj\n\
                    trailer<</Root 1 0 R>>\n%%EOF\n";
        std::fs::write(&empty, body).unwrap();
        assert!(matches!(parse_pdf(&empty).unwrap(), Parsed::NoText));

        assert!(parse_pdf(&fixture("truncated.pdf")).is_err());
        // Password-protected: the v1 scope has no password prompt, so this is
        // a per-file error, never a panic.
        assert!(parse_pdf(&fixture("encrypted.pdf")).is_err());
    }
}
