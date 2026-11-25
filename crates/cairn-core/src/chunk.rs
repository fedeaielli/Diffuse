use crate::model::{Chunk, FileKind, LocatorKind, RawDocument, MAX_CHUNK_TOKENS, MAX_SEQUENCE_TOKENS};
use tokenizers::Tokenizer;

#[derive(Debug, thiserror::Error)]
pub enum ChunkError {
    #[error("tokenizer: {0}")]
    Tokenizer(#[from] tokenizers::Error),
    #[error("chunk needs {got} tokens, model allows {max}")]
    Budget { got: usize, max: usize },
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, ChunkError>;

/// Chunks by real tokenizer tokens, never by chars/token estimates.
/// e5-small has a 512-token ceiling including two special tokens and the
/// `passage: ` prefix, so a raw chunk is capped at 480 tokens.
pub struct Chunker {
    tokenizer: Tokenizer,
    max_tokens: usize,
    overlap: usize,
}

impl Chunker {
    pub fn from_file(path: impl AsRef<std::path::Path>, max_tokens: usize) -> Result<Self> {
        let tokenizer = Tokenizer::from_file(path)?;
        Ok(Self {
            tokenizer,
            max_tokens: max_tokens.min(MAX_CHUNK_TOKENS),
            overlap: (max_tokens / 7).max(8),
        })
    }

    pub fn from_tokenizer(tokenizer: Tokenizer, max_tokens: usize) -> Self {
        Self {
            tokenizer,
            max_tokens: max_tokens.min(MAX_CHUNK_TOKENS),
            overlap: (max_tokens / 7).max(8),
        }
    }

    /// Settings override the built-in 1/7 overlap. Kept below `max_tokens` so
    /// the step never becomes zero.
    pub fn with_overlap(mut self, overlap: usize) -> Self {
        self.overlap = overlap
            .max(8)
            .min(self.max_tokens.saturating_sub(1));
        self
    }

    pub fn tokenizer(&self) -> &Tokenizer {
        &self.tokenizer
    }

    /// The embedding text is prefixed and gets special tokens. This asserts
    /// the real encoded length stays under the model's 512-token ceiling.
    pub fn assert_budget(&self, text: &str) -> Result<usize> {
        let encoded = self.tokenizer.encode(format!("passage: {text}"), true)?;
        let n = encoded.get_ids().len();
        if n > MAX_SEQUENCE_TOKENS {
            return Err(ChunkError::Budget {
                got: n,
                max: MAX_SEQUENCE_TOKENS,
            });
        }
        Ok(n)
    }

    pub fn chunk(&self, doc: &RawDocument) -> Result<Vec<Chunk>> {
        if doc.text.trim().is_empty() {
            return Ok(Vec::new());
        }
        let encoding = self.tokenizer.encode(doc.text.as_str(), false)?;
        let ids = encoding.get_ids();
        let offsets = encoding.get_offsets();
        if ids.is_empty() {
            return Ok(Vec::new());
        }

        let page_spans: Vec<(usize, usize, usize)> = build_page_spans(doc);
        let step = self.max_tokens.saturating_sub(self.overlap).max(1);
        let bytes = doc.text.as_bytes();
        let mut out = Vec::new();
        let mut start = 0;

        while start < ids.len() {
            let mut end = (start + self.max_tokens).min(ids.len());
            if end < ids.len() {
                // Prefer a line boundary in the last eighth of the window so
                // citations land on whole lines and code stays readable.
                let tail = start + (self.max_tokens * 7 / 8);
                let mut best = None;
                for j in (tail..end).rev() {
                    let b = offsets[j].0;
                    if b < bytes.len() && bytes[b] == b'\n' {
                        best = Some(j + 1);
                        break;
                    }
                }
                if let Some(j) = best {
                    if j - start >= self.max_tokens / 2 {
                        end = j;
                    }
                }
            }
            if end == start {
                end = (start + 1).min(ids.len());
            }

            let from = offsets[start].0;
            let to = offsets[end - 1].1;
            let text = doc.text.get(from..to).unwrap_or("").trim().to_string();
            if !text.is_empty() {
                let tokens = end - start;
                let line_start = count_newlines(bytes, from) + 1;
                let line_end = count_newlines(bytes, to) + 1;
                let (page_start, page_end) = pages_for(&page_spans, from, to);
                let (locator_kind, locator_start, locator_end) = self.locator(doc, line_start, page_start, page_end, out.len());
                out.push(Chunk {
                    text,
                    tokens,
                    start_line: if locator_kind == LocatorKind::Lines { Some(line_start) } else { None },
                    end_line: if locator_kind == LocatorKind::Lines { Some(line_end) } else { None },
                    page_start,
                    page_end,
                    locator_kind,
                    locator_start,
                    locator_end,
                });
            }
            if end >= ids.len() {
                break;
            }
            start += step;
        }
        Ok(out)
    }

    fn locator(
        &self,
        doc: &RawDocument,
        line_start: usize,
        page_start: Option<usize>,
        page_end: Option<usize>,
        ordinal: usize,
    ) -> (LocatorKind, Option<usize>, Option<usize>) {
        match doc.kind {
            FileKind::Pdf => (LocatorKind::Page, page_start, page_end),
            FileKind::Docx | FileKind::Odt => (LocatorKind::Paragraph, Some(line_start), Some(line_start)),
            FileKind::Epub => (LocatorKind::Chapter, page_start, None),
            FileKind::Html => (LocatorKind::Section, Some(ordinal + 1), None),
            FileKind::Image => (LocatorKind::Image, Some(1), None),
            _ => (LocatorKind::Lines, Some(line_start), None),
        }
    }
}

fn count_newlines(bytes: &[u8], upto: usize) -> usize {
    bytes[..upto.min(bytes.len())]
        .iter()
        .filter(|b| **b == b'\n')
        .count()
}

fn build_page_spans(doc: &RawDocument) -> Vec<(usize, usize, usize)> {
    if doc.pages.is_empty() {
        return Vec::new();
    }
    let mut spans = Vec::new();
    let mut cursor = 0;
    for (i, page) in doc.pages.iter().enumerate() {
        let start = cursor;
        let end = start + page.len();
        spans.push((start, end, i + 1));
        cursor = end + 2; // pages joined with "\n\n"
    }
    spans
}

fn pages_for(spans: &[(usize, usize, usize)], from: usize, to: usize) -> (Option<usize>, Option<usize>) {
    if spans.is_empty() {
        return (None, None);
    }
    let first = spans
        .iter()
        .find(|(_, end, _)| *end >= from)
        .map(|(_, _, n)| *n);
    let last = spans
        .iter()
        .rev()
        .find(|(start, _, _)| *start < to)
        .map(|(_, _, n)| *n);
    (first.or(Some(1)), last.or(first))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tiny_tokenizer() -> Tokenizer {
        // A fixed WordLevel vocab keeps tests offline. Offsets are byte offsets,
        // the same contract the real SentencePiece tokenizer provides.
        let words = "riga fattura elettronica ciao mondo 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19";
        let mut vocab = ahash::AHashMap::new();
        vocab.insert("[UNK]".to_string(), 0u32);
        for (i, word) in words.split_whitespace().enumerate() {
            vocab.insert(word.to_string(), i as u32 + 1);
        }
        let model = tokenizers::models::wordlevel::WordLevel::builder()
            .vocab(vocab)
            .unk_token("[UNK]".into())
            .build()
            .unwrap();
        let mut tokenizer = Tokenizer::new(model);
        tokenizer.with_pre_tokenizer(Some(
            tokenizers::pre_tokenizers::whitespace::Whitespace::default(),
        ));
        tokenizer
    }

    #[test]
    fn chunk_never_exceeds_budget_and_keeps_offsets() {
        let chunker = Chunker::from_tokenizer(tiny_tokenizer(), 8);
        let text = (0..20)
            .map(|i| format!("riga {i} fattura elettronica\n"))
            .collect::<String>();
        let doc = RawDocument::new("note.md".into(), FileKind::Markdown, text);
        let chunks = chunker.chunk(&doc).unwrap();
        assert!(!chunks.is_empty());
        for chunk in &chunks {
            assert!(chunk.tokens <= 8);
            assert!(!chunk.text.is_empty());
            assert!(chunk.start_line.is_some());
        }
        assert!(chunks.iter().any(|c| c.start_line.unwrap() > 1));
    }

    #[test]
    fn empty_pdf_page_does_not_shift_later_page_numbers() {
        let mut doc = RawDocument::new("blank.pdf".into(), FileKind::Pdf, String::new());
        doc.pages = vec!["riga 0".into(), "".into(), "riga 1".into()];
        doc.text = doc.pages.join("\n\n");
        let spans = build_page_spans(&doc);
        let at = doc.text.find("riga 1").unwrap();
        assert_eq!(pages_for(&spans, at, at + 6), (Some(3), Some(3)));
    }

    #[test]
    fn locator_labels_are_honest() {
        assert_eq!(
            LocatorKind::Page.label(Some(12), Some(13), None, None, None, None),
            "p. 12–13"
        );
        assert_eq!(
            LocatorKind::Page.label(Some(12), Some(12), None, None, None, None),
            "p. 12"
        );
        assert_eq!(
            LocatorKind::Lines.label(None, None, Some(3), Some(7), None, None),
            "L3–7"
        );
    }
}
