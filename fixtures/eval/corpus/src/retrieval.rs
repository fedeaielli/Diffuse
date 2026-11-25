//! FTS sanitization for natural questions.
//!
//! SQLite MATCH has its own grammar: operators, parentheses and quotes would
//! either error or silently change the meaning. The sanitizer tokenizes the
//! question and rebuilds an OR expression.

const MAX_TERMS: usize = 32;
const PREFIX_MIN_CHARS: usize = 5;

/// Turns a natural question into tokens joined with `OR`. Long tokens get a
/// prefix so "deployment" still finds "deploy". The raw question is never
/// passed to MATCH.
pub fn fts_query(question: &str) -> Option<String> {
    let mut tokens: Vec<String> = Vec::new();
    for raw in question.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
        if raw.is_empty() {
            continue;
        }
        let token = raw.to_lowercase();
        if !tokens.contains(&token) {
            tokens.push(token);
        }
        if tokens.len() == MAX_TERMS {
            break;
        }
    }
    if tokens.is_empty() {
        return None;
    }
    Some(
        tokens
            .into_iter()
            .map(|token| {
                if token.chars().count() >= PREFIX_MIN_CHARS {
                    format!("{token}*")
                } else {
                    format!("\"{token}\"")
                }
            })
            .collect::<Vec<_>>()
            .join(" OR "),
    )
}
