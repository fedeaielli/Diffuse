use crate::model::{FileKind, RawDocument};
use quick_xml::events::Event;
use quick_xml::Reader;
use std::fs;
use std::io::Read;
use std::path::Path;
use zip::ZipArchive;

#[derive(Debug, thiserror::Error)]
pub enum ParseError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("zip: {0}")]
    Zip(#[from] zip::result::ZipError),
    #[error("xml: {0}")]
    Xml(#[from] quick_xml::Error),
    #[error("pdf extractor panicked")]
    PdfPanic,
    #[error("pdf: {0}")]
    Pdf(String),
}

pub type Result<T> = std::result::Result<T, ParseError>;

pub fn kind_for(path: &Path) -> FileKind {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "md" | "markdown" | "mdx" => FileKind::Markdown,
        "html" | "htm" => FileKind::Html,
        "docx" => FileKind::Docx,
        "odt" => FileKind::Odt,
        "epub" => FileKind::Epub,
        "pdf" => FileKind::Pdf,
        "png" | "jpg" | "jpeg" | "webp" | "gif" => FileKind::Image,
        "txt" | "json" | "jsonl" | "yaml" | "yml" | "toml" | "csv" | "ini" | "conf"
        | "py" | "rs" | "js" | "jsx" | "ts" | "tsx" | "go" | "c" | "h" | "cpp" | "hpp"
        | "java" | "rb" | "sh" | "sql" | "xml" | "css" | "scss" | "vue" | "svelte" => {
            FileKind::Text
        }
        _ => FileKind::Other,
    }
}

pub fn parse(rel_path: &str, abs: &Path) -> Result<RawDocument> {
    let kind = kind_for(abs);
    match kind {
        FileKind::Pdf => parse_pdf(rel_path, abs),
        FileKind::Docx => parse_zip_xml(rel_path, abs, FileKind::Docx, "word/document.xml"),
        FileKind::Odt => parse_zip_xml(rel_path, abs, FileKind::Odt, "content.xml"),
        FileKind::Epub => parse_epub(rel_path, abs),
        FileKind::Html => {
            let text = fs::read_to_string(abs)?;
            Ok(RawDocument::new(
                rel_path.into(),
                kind,
                html2text::from_read(text.as_bytes(), 100),
            ))
        }
        FileKind::Image => Ok(RawDocument::new(rel_path.into(), kind, String::new())),
        _ => parse_text(rel_path, abs, kind),
    }
}

fn parse_text(rel_path: &str, abs: &Path, kind: FileKind) -> Result<RawDocument> {
    let bytes = fs::read(abs)?;
    if bytes.iter().take(8192).any(|b| *b == 0) {
        return Ok(RawDocument::new(rel_path.into(), FileKind::Other, String::new()));
    }
    Ok(RawDocument::new(
        rel_path.into(),
        kind,
        String::from_utf8_lossy(&bytes).into_owned(),
    ))
}

/// pdf-extract can panic on malformed files: keep the process alive and report
/// a per-file error instead. Page separators are form feeds; when the extractor
/// does not emit them we fall back to a single page.
/// shortcut: page-accurate extraction with pdfium is M4/v1.1.
fn parse_pdf(rel_path: &str, abs: &Path) -> Result<RawDocument> {
    let path = abs.to_path_buf();
    let extracted = std::panic::catch_unwind(move || pdf_extract::extract_text(&path))
        .map_err(|_| ParseError::PdfPanic)?
        .map_err(|e| ParseError::Pdf(e.to_string()))?;
    let pages: Vec<String> = if extracted.contains('\x0C') {
        extracted
            .split('\x0C')
            .map(|p| p.trim().to_string())
            .filter(|p| !p.is_empty())
            .collect()
    } else {
        vec![extracted.trim().to_string()]
    };
    let text = pages.join("\n\n");
    let mut doc = RawDocument::new(rel_path.into(), FileKind::Pdf, text);
    doc.pages = pages;
    doc.parser_version = "pdf-extract:v1";
    Ok(doc)
}

fn parse_zip_xml(
    rel_path: &str,
    abs: &Path,
    kind: FileKind,
    member: &str,
) -> Result<RawDocument> {
    let file = fs::File::open(abs)?;
    let mut archive = ZipArchive::new(file)?;
    let mut xml = archive.by_name(member)?;
    let mut bytes = Vec::new();
    xml.read_to_end(&mut bytes)?;
    let mut doc = RawDocument::new(rel_path.into(), kind, xml_plain_text(&bytes));
    doc.parser_version = "zip-xml:v1";
    Ok(doc)
}

/// Keeps text nodes only. Paragraph starts become newlines so chunk boundaries
/// prefer them; tags and attributes never reach the index.
fn xml_plain_text(bytes: &[u8]) -> String {
    let mut reader = Reader::from_reader(bytes);
    let mut out = String::new();
    loop {
        match reader.read_event() {
            Ok(Event::Start(e)) => {
                let name = e.local_name();
                let name = name.as_ref();
                if name == b"p" || name == b"br" || name == b"tab" {
                    out.push('\n');
                }
            }
            Ok(Event::Text(e)) => {
                if let Ok(s) = e.unescape() {
                    out.push_str(&s);
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
    }
    out
}

fn parse_epub(rel_path: &str, abs: &Path) -> Result<RawDocument> {
    let file = fs::File::open(abs)?;
    let mut archive = ZipArchive::new(file)?;
    let mut chapters = Vec::new();
    for i in 0..archive.len() {
        let name = archive.by_index(i)?.name().to_string();
        if !name.ends_with(".xhtml") && !name.ends_with(".html") && !name.ends_with(".htm") {
            continue;
        }
        let mut entry = archive.by_index(i)?;
        let mut bytes = Vec::new();
        entry.read_to_end(&mut bytes)?;
        let text = html2text::from_read(bytes.as_slice(), 100).trim().to_string();
        if !text.is_empty() {
            chapters.push(text);
        }
    }
    let text = chapters.join("\n\n");
    let mut doc = RawDocument::new(rel_path.into(), FileKind::Epub, text);
    doc.pages = chapters; // EPUB spine items, used as chapter locators
    doc.parser_version = "epub:v1";
    Ok(doc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_kinds() {
        assert_eq!(kind_for(Path::new("a/b.md")), FileKind::Markdown);
        assert_eq!(kind_for(Path::new("a/b.PDF")), FileKind::Pdf);
        assert_eq!(kind_for(Path::new("a/b.rs")), FileKind::Text);
        assert_eq!(kind_for(Path::new("a/b.bin")), FileKind::Other);
    }

    #[test]
    fn xml_plain_text_keeps_paragraph_breaks_and_drops_tags() {
        let xml = br#"<?xml version="1.0"?><root><w:p><w:t>Ciao</w:t></w:p><w:p><w:t>mondo</w:t></w:p></root>"#;
        assert_eq!(xml_plain_text(xml).trim(), "Ciao\nmondo");
    }
}
