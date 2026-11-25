use serde::{Deserialize, Serialize};

pub const EMBEDDING_MODEL: &str = "intfloat/multilingual-e5-small";
pub const EMBEDDING_DIM: usize = 384;
pub const MAX_CHUNK_TOKENS: usize = 320;
pub const MAX_SEQUENCE_TOKENS: usize = 512;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    Text,
    Markdown,
    Html,
    Docx,
    Odt,
    Epub,
    Pdf,
    Image,
    Other,
}

impl FileKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Markdown => "markdown",
            Self::Html => "html",
            Self::Docx => "docx",
            Self::Odt => "odt",
            Self::Epub => "epub",
            Self::Pdf => "pdf",
            Self::Image => "image",
            Self::Other => "other",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LocatorKind {
    /// PDF, `page_start`-`page_end` (a chunk may cross a page boundary).
    Page,
    /// Plain text and code, `start_line`-`end_line`, 1-based.
    Lines,
    /// DOCX/ODT, `locator_start`-`locator_end` paragraph numbers.
    Paragraph,
    /// EPUB, `locator_start` is the spine chapter number.
    Chapter,
    /// HTML, `locator_start` is the nearest preceding heading index.
    Section,
    /// Image caption / OCR.
    Image,
}

impl LocatorKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Lines => "lines",
            Self::Paragraph => "paragraph",
            Self::Chapter => "chapter",
            Self::Section => "section",
            Self::Image => "image",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s {
            "page" => Self::Page,
            "paragraph" => Self::Paragraph,
            "chapter" => Self::Chapter,
            "section" => Self::Section,
            "image" => Self::Image,
            _ => Self::Lines,
        }
    }

    /// Human label for a citation chip.
    pub fn label(
        self,
        page_start: Option<usize>,
        page_end: Option<usize>,
        line_start: Option<usize>,
        line_end: Option<usize>,
        loc_start: Option<usize>,
        loc_end: Option<usize>,
    ) -> String {
        match self {
            Self::Page => match (page_start, page_end) {
                (Some(a), Some(b)) if a == b => format!("p. {a}"),
                (Some(a), Some(b)) => format!("p. {a}–{b}"),
                _ => "p. ?".to_string(),
            },
            Self::Lines => match (line_start, line_end) {
                (Some(a), Some(b)) if a == b => format!("L{a}"),
                (Some(a), Some(b)) => format!("L{a}–{b}"),
                _ => "L?".to_string(),
            },
            Self::Paragraph => match (loc_start, loc_end) {
                (Some(a), Some(b)) if a == b => format!("¶ {a}"),
                (Some(a), Some(b)) => format!("¶ {a}–{b}"),
                _ => "¶ ?".to_string(),
            },
            Self::Chapter => match loc_start {
                Some(a) => format!("ch. {a}"),
                None => "ch. ?".to_string(),
            },
            Self::Section => match loc_start {
                Some(a) => format!("§ {a}"),
                None => "§ ?".to_string(),
            },
            Self::Image => "image".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EdgeKind {
    Link,
    Wikilink,
    Tag,
    Image,
}

impl EdgeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Link => "link",
            Self::Wikilink => "wikilink",
            Self::Tag => "tag",
            Self::Image => "image",
        }
    }
}

/// Text extracted from one file, with optional page boundaries.
#[derive(Debug, Clone)]
pub struct RawDocument {
    pub rel_path: String,
    pub kind: FileKind,
    pub text: String,
    /// 1-based page texts. Empty when the format has no stable pages.
    pub pages: Vec<String>,
    pub parser_version: &'static str,
}

impl RawDocument {
    pub fn new(rel_path: String, kind: FileKind, text: String) -> Self {
        Self {
            rel_path,
            kind,
            text,
            pages: Vec::new(),
            parser_version: "v1",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Chunk {
    pub text: String,
    pub tokens: usize,
    pub start_line: Option<usize>,
    pub end_line: Option<usize>,
    pub page_start: Option<usize>,
    pub page_end: Option<usize>,
    pub locator_kind: LocatorKind,
    pub locator_start: Option<usize>,
    pub locator_end: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct Edge {
    pub src_path: String,
    pub dst_path: String,
    pub kind: EdgeKind,
}

#[derive(Debug, Clone)]
pub struct ChunkRow {
    pub id: i64,
    pub file_id: i64,
    pub rel_path: String,
    pub ordinal: usize,
    pub text: String,
    pub page_start: Option<usize>,
    pub page_end: Option<usize>,
    pub locator: String,
}

/// A validated source marker. Shared by the UI, the DB (`citations_json`) and
/// the chat layer so a citation never loses its chunk id on the way to disk.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Citation {
    pub number: usize,
    pub chunk_id: i64,
    pub rel_path: String,
    pub locator: String,
    pub preview: String,
}
