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
pub use db::Db;
pub use embed::{CandleEmbedder, Embedder, FakeEmbedder};
pub use index::{index_project, IndexEvent, IndexStats};
pub use model::*;
pub use retrieve::{retrieve, RetrievalHit, RetrievalOptions};
