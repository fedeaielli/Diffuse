//! Cairn core: local-first indexing and retrieval. No UI, no Tauri.
//!
//! The M0.5 spike uses exactly these modules through `cairn-cli`, so a bad
//! embedding model or a slow chunker is caught before any UI is written.

pub mod chat;
pub mod chunk;
pub mod db;
pub mod embed;
pub mod eval;
pub mod index;
pub mod links;
pub mod model;
pub mod parse;
pub mod retrieve;

pub use chunk::Chunker;
pub use db::{Db, FileView, ProjectRow};
#[cfg(feature = "candle-ref")]
pub use embed::CandleEmbedder;
pub use embed::{Embedder, FakeEmbedder, OnnxEmbedder};
pub use index::{index_project, index_project_cancellable, IndexEvent, IndexStats};
pub use model::*;
pub use retrieve::{retrieve, RetrievalHit, RetrievalMode, RetrievalOptions};
