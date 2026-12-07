use std::sync::OnceLock;

use tokenizers::Tokenizer;

use crate::error::{Error, Result};
use crate::model::{Chunk, Page};

/// The e5 tokenizer is bundled: chunking must work offline even when the ONNX
/// weights are not downloaded yet (FTS-only mode). SHA-256 is pinned in
/// fixtures/supply-chain.json.
const TOKENIZER_JSON: &[u8] = include_bytes!("../assets/e5-tokenizer.json");
const PASSAGE_PREFIX: &str = "passage: ";

/// A chunk never exceeds this many raw tokens; with the e5 prefix and the two
/// special tokens it stays inside the model's 512.
pub const MAX_RAW_TOKENS: usize = 480;
const MAX_WINDOW_TOKENS: usize = 512;

static TOKENIZER: OnceLock<Tokenizer> = OnceLock::new();

pub fn tokenizer() -> &'static Tokenizer {
    TOKENIZER.get_or_init(|| {
        serde_json::from_slice(TOKENIZER_JSON).expect("bundled e5 tokenizer is valid JSON")
    })
}

pub fn count_tokens(text: &str) -> Result<usize> {
    let encoding = tokenizer()
        .encode(text, false)
        .map_err(|e| Error::Tokenizer(e.to_string()))?;
    Ok(encoding.len())
}

/// Tokens as the model sees them: prefix plus special tokens.
pub fn window_tokens(text: &str) -> Result<usize> {
    let encoding = tokenizer()
        .encode(format!("{PASSAGE_PREFIX}{text}").as_str(), true)
        .map_err(|e| Error::Tokenizer(e.to_string()))?;
    Ok(encoding.len())
}

#[derive(Debug, Clone, Copy)]
pub struct ChunkOptions {
    pub max_tokens: usize,
    pub overlap: usize,
}

impl Default for ChunkOptions {
    fn default() -> Self {
        Self {
            max_tokens: 256,
            overlap: 32,
        }
    }
}

impl ChunkOptions {
    pub fn validate(self) -> Result<Self> {
        if self.max_tokens == 0 || self.max_tokens > MAX_RAW_TOKENS {
            return Err(Error::Message(format!(
                "chunk size must be 1..={MAX_RAW_TOKENS} tokens"
            )));
        }
        if self.overlap >= self.max_tokens {
            return Err(Error::Message("overlap must be smaller than chunk size".into()));
        }
        Ok(self)
    }
}

/// Cuts on real e5 token boundaries. Prefers the last newline in the final
/// quarter of the window, and only if it keeps at least half the window.
pub fn chunk_text(text: &str, opts: ChunkOptions) -> Result<Vec<Chunk>> {
    let line_starts = line_starts(text);
    let mut chunks = Vec::new();
    for (byte_start, byte_end) in windows(text, opts)? {
        let slice = &text[byte_start..byte_end];
        if slice.trim().is_empty() {
            continue;
        }
        let tokens = checked_tokens(slice)?;
        let start_line = line_of(&line_starts, byte_start) + 1;
        let end_line = line_of(&line_starts, byte_end.saturating_sub(1)) + 1;
        chunks.push(Chunk {
            ordinal: chunks.len() as i64,
            text: slice.to_string(),
            tokens: tokens as i64,
            start_line: Some(start_line as i64),
            end_line: Some(end_line as i64),
            page_start: None,
            page_end: None,
            locator_kind: "line",
            locator_start: start_line as i64,
            locator_end: end_line as i64,
        });
    }
    Ok(chunks)
}

/// Chunks PDF pages as one stream so short pages merge, while locators keep
/// the real page numbers. Blank pages stay in place but produce no chunk.
pub fn chunk_pages(pages: &[Page], opts: ChunkOptions) -> Result<Vec<Chunk>> {
    let mut text = String::new();
    let mut ranges: Vec<(usize, usize, i64)> = Vec::new();
    for page in pages {
        if page.text.trim().is_empty() {
            continue;
        }
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        let start = text.len();
        text.push_str(&page.text);
        ranges.push((start, text.len(), page.number));
    }

    let mut chunks = Vec::new();
    for (byte_start, byte_end) in windows(&text, opts)? {
        let slice = &text[byte_start..byte_end];
        if slice.trim().is_empty() {
            continue;
        }
        let first = ranges
            .iter()
            .find(|(start, end, _)| byte_start < *end && byte_end > *start)
            .map(|(_, _, number)| *number);
        let last = ranges
            .iter()
            .rev()
            .find(|(start, end, _)| byte_start < *end && byte_end > *start)
            .map(|(_, _, number)| *number);
        let (Some(page_start), Some(page_end)) = (first, last) else {
            continue;
        };
        let tokens = checked_tokens(slice)?;
        chunks.push(Chunk {
            ordinal: chunks.len() as i64,
            text: slice.to_string(),
            tokens: tokens as i64,
            start_line: None,
            end_line: None,
            page_start: Some(page_start),
            page_end: Some(page_end),
            locator_kind: "page",
            locator_start: page_start,
            locator_end: page_end,
        });
    }
    Ok(chunks)
}

fn checked_tokens(slice: &str) -> Result<usize> {
    let tokens = count_tokens(slice)?;
    // 480 raw tokens plus the passage prefix and two special tokens stay
    // below 512, so the window count needs no second encode here.
    if tokens > MAX_RAW_TOKENS {
        // A single token window can never grow past the budget; this is a bug
        // in the cutter, not a data condition.
        return Err(Error::Message(format!(
            "chunk of {tokens} tokens does not fit the budget"
        )));
    }
    Ok(tokens)
}

/// Byte ranges of the token windows. Shared by text and page chunking so both
/// obey the same budget and overlap rules.
fn windows(text: &str, opts: ChunkOptions) -> Result<Vec<(usize, usize)>> {
    let opts = opts.validate()?;
    let encoding = tokenizer()
        .encode(text, false)
        .map_err(|e| Error::Tokenizer(e.to_string()))?;
    let offsets = encoding.get_offsets();
    if offsets.is_empty() {
        return Ok(Vec::new());
    }

    let mut out = Vec::new();
    let mut start = 0usize;
    while start < offsets.len() {
        let mut end = (start + opts.max_tokens).min(offsets.len());
        if end < offsets.len() {
            let tail = end - opts.max_tokens / 4;
            if tail > start {
                let from = offsets[tail].0;
                let to = offsets[end - 1].1;
                if let Some(rel) = text[from..to].rfind('\n') {
                    let cut = from + rel;
                    let cut_tok = offsets.partition_point(|o| o.0 <= cut);
                    if cut_tok > start + opts.max_tokens / 2 {
                        end = cut_tok;
                    }
                }
            }
        }

        out.push((offsets[start].0, offsets[end - 1].1));
        if end >= offsets.len() {
            break;
        }
        let next = end.saturating_sub(opts.overlap);
        start = if next > start { next } else { end };
    }
    Ok(out)
}

fn line_starts(text: &str) -> Vec<usize> {
    let mut starts = vec![0];
    for (i, byte) in text.bytes().enumerate() {
        if byte == b'\n' {
            starts.push(i + 1);
        }
    }
    starts
}

fn line_of(starts: &[usize], byte: usize) -> usize {
    starts.partition_point(|&s| s <= byte).saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_chunk_fits_the_window() {
        let text = (0..1200)
            .map(|i| format!("Riga {i}: il gatto dorme sul tavolo e sogna il mare."))
            .collect::<Vec<_>>()
            .join("\n");
        let chunks = chunk_text(&text, ChunkOptions::default()).unwrap();
        assert!(chunks.len() > 1);
        for chunk in &chunks {
            let raw = count_tokens(&chunk.text).unwrap();
            let windowed = window_tokens(&chunk.text).unwrap();
            assert!(raw <= MAX_RAW_TOKENS, "raw {raw}");
            assert!(windowed <= MAX_WINDOW_TOKENS, "windowed {windowed}");
            assert_eq!(chunk.tokens as usize, raw);
        }
    }

    #[test]
    fn an_unbroken_word_still_cuts() {
        let text = "supercalifragilistic".repeat(400);
        let chunks = chunk_text(&text, ChunkOptions::default()).unwrap();
        assert!(chunks.len() > 1);
        for chunk in &chunks {
            assert!(window_tokens(&chunk.text).unwrap() <= MAX_WINDOW_TOKENS);
        }
    }

    #[test]
    fn locators_follow_lines() {
        let text = "one\ntwo\nthree\nfour\n";
        let chunks = chunk_text(text, ChunkOptions::default()).unwrap();
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].locator_kind, "line");
        assert_eq!(chunks[0].locator_start, 1);
        assert!(chunks[0].locator_end >= 4);
    }

    #[test]
    fn rejects_a_bad_budget() {
        assert!(ChunkOptions { max_tokens: 500, overlap: 0 }.validate().is_err());
        assert!(ChunkOptions { max_tokens: 320, overlap: 320 }.validate().is_err());
        assert!(ChunkOptions { max_tokens: 320, overlap: 45 }.validate().is_ok());
    }

    #[test]
    fn pages_keep_their_numbers_across_a_blank_page() {
        let pages = vec![
            Page { number: 1, text: String::new() },
            Page { number: 2, text: "The deploy waits for the health check.".into() },
            Page { number: 3, text: "A short closing line.".into() },
        ];
        let chunks = chunk_pages(&pages, ChunkOptions::default()).unwrap();
        assert_eq!(chunks.len(), 1);
        assert_eq!(chunks[0].locator_kind, "page");
        assert_eq!(chunks[0].locator_start, 2);
        assert_eq!(chunks[0].locator_end, 3);
        assert!(chunks[0].locator() == "p. 2–3");
    }
}
