use std::path::Path;

use crate::error::Result;
use crate::parse::Parsed;

/// ponytail: PDFs are walked but skipped until M2 adds the bundled PDFium
/// parser; the index records them as `skipped`, not as errors.
pub fn parse_pdf(_path: &Path) -> Result<Parsed> {
    Ok(Parsed::Unsupported)
}
