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

#[derive(Debug, Clone, Serialize)]
pub struct Project {
    pub id: i64,
    pub path: String,
    pub name: String,
    pub added_at: i64,
    pub last_opened_at: Option<i64>,
    pub status: String,
}

/// A row of the file tree: no absolute path ever leaves the backend.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub rel_path: String,
    pub kind: String,
    pub status: String,
    pub error: Option<String>,
    pub size: i64,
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

/// The one place line/page locators are formatted. Database rows keep the
/// kind and numbers apart, so search results build them here too.
pub fn locator_text(kind: &str, start: i64, end: i64) -> String {
    match kind {
        "page" => format!("p. {start}–{end}"),
        _ => format!("L{start}–{end}"),
    }
}

impl Chunk {
    pub fn locator(&self) -> String {
        locator_text(self.locator_kind, self.locator_start, self.locator_end)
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

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IndexReport {
    pub files_seen: usize,
    pub files_indexed: usize,
    pub files_skipped: usize,
    pub files_failed: usize,
    pub chunks: usize,
    pub cancelled: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct IndexProgress {
    pub done: usize,
    pub total: usize,
    pub file: String,
}

/// A global chat has `project_id = None`; a project chat is scoped to one
/// project and never appears among the globals.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Chat {
    pub id: i64,
    pub project_id: Option<i64>,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
    /// Per-chat overrides (`{"topK": n}`); NULL means use the profile.
    pub settings_json: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredMessage {
    pub id: i64,
    pub chat_id: i64,
    pub role: String,
    pub content: String,
    pub reasoning: Option<String>,
    pub created_at: i64,
    pub model: Option<String>,
    pub tokens_in: Option<i64>,
    pub tokens_out: Option<i64>,
    pub citations_json: Option<String>,
    pub error: Option<String>,
    pub duration_ms: Option<i64>,
    pub attachments_json: Option<String>,
}

/// Everything a finished turn persists; `None` fields stay NULL.
#[derive(Debug, Clone, Default)]
pub struct NewMessage {
    pub duration_ms: Option<i64>,
    pub role: String,
    pub content: String,
    pub reasoning: Option<String>,
    pub model: Option<String>,
    pub tokens_in: Option<i64>,
    pub tokens_out: Option<i64>,
    pub citations_json: Option<String>,
    pub error: Option<String>,
    pub attachments_json: Option<String>,
}
