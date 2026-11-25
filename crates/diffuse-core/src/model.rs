use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FileKind {
    Text,
    Markdown,
    Code,
    Pdf,
}

impl FileKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Markdown => "markdown",
            Self::Code => "code",
            Self::Pdf => "pdf",
        }
    }

    pub fn from_path(path: &str) -> Self {
        let ext = path.rsplit_once('.').map(|(_, ext)| ext.to_ascii_lowercase());
        match ext.as_deref() {
            Some("md" | "markdown" | "mdown" | "mkd") => Self::Markdown,
            Some("pdf") => Self::Pdf,
            Some(
                "c" | "h" | "cc" | "cpp" | "cxx" | "hh" | "hpp" | "hxx" | "css" | "go" | "html"
                | "htm" | "java" | "js" | "jsx" | "mjs" | "cjs" | "json" | "jsonc" | "py" | "rs"
                | "sh" | "bash" | "zsh" | "sql" | "svelte" | "toml" | "ts" | "tsx" | "vue"
                | "xml" | "yaml" | "yml",
            ) => Self::Code,
            _ => Self::Text,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileStatus {
    Indexed,
    NoText,
    Skipped,
    Error,
}

impl FileStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Indexed => "indexed",
            Self::NoText => "no_text",
            Self::Skipped => "skipped",
            Self::Error => "error",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Project {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub added_at: i64,
    pub last_opened_at: Option<i64>,
    pub status: String,
}

/// One unit of retrievable text. Locators are 1-based: lines for text and
/// code, PDF page indices for PDFs.
#[derive(Debug, Clone, PartialEq)]
pub struct Chunk {
    pub ordinal: i64,
    pub text: String,
    pub tokens: i64,
    pub start_line: Option<i64>,
    pub end_line: Option<i64>,
    pub page_start: Option<i64>,
    pub page_end: Option<i64>,
    pub locator_kind: &'static str,
    pub locator_start: i64,
    pub locator_end: i64,
}

impl Chunk {
    pub fn locator(&self) -> String {
        match self.locator_kind {
            "page" => format!("p. {}–{}", self.locator_start, self.locator_end),
            _ => format!("L{}–{}", self.locator_start, self.locator_end),
        }
    }
}

#[derive(Debug, Clone)]
pub struct RawDocument {
    pub text: String,
    pub pages: Vec<Page>,
}

#[derive(Debug, Clone)]
pub struct Page {
    /// 1-based PDF index, not the printed page number.
    pub number: i64,
    pub text: String,
}

impl RawDocument {
    pub fn text_only(text: String) -> Self {
        Self {
            text,
            pages: Vec::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct Hit {
    pub chunk_id: i64,
    pub project_id: i64,
    pub project_name: String,
    pub rel_path: String,
    pub text: String,
    pub locator: String,
    pub score: f32,
}

#[derive(Debug, Clone, Default)]
pub struct IndexReport {
    pub files_seen: usize,
    pub files_indexed: usize,
    pub files_skipped: usize,
    pub files_failed: usize,
    pub chunks: usize,
    pub cancelled: bool,
}

#[derive(Debug, Clone)]
pub struct IndexProgress {
    pub done: usize,
    pub total: usize,
    pub file: String,
}
