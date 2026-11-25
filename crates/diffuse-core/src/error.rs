use std::path::PathBuf;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("i/o: {0}")]
    Io(#[from] std::io::Error),
    #[error("database: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
    #[error("not a directory: {}", .0.display())]
    NotADirectory(PathBuf),
    #[error("path escapes the project root: {0}")]
    PathEscape(String),
    #[error("refusing a filesystem, home or system directory: {}", .0.display())]
    UnsafeRoot(PathBuf),
    #[error("file is too large: {0}")]
    TooLarge(String),
    #[error("keyring unavailable: {0}")]
    Keyring(String),
    #[error("tokenizer: {0}")]
    Tokenizer(String),
    #[error("{0}")]
    Message(String),
}

pub type Result<T> = std::result::Result<T, Error>;
