use std::path::Path;

use crate::error::Result;
use crate::model::{FileKind, RawDocument};

pub mod links;
pub mod pdf;
pub mod text;

pub enum Parsed {
    Document(RawDocument),
    NoText,
    Unsupported,
}

pub fn parse(path: &Path, kind: FileKind) -> Result<Parsed> {
    match kind {
        FileKind::Pdf => pdf::parse_pdf(path),
        _ => Ok(match text::parse_text(path)? {
            Some(doc) => Parsed::Document(doc),
            None => Parsed::NoText,
        }),
    }
}
