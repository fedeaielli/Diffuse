use crate::db::Db;
use crate::error::Result;
use crate::model::Hit;

const MAX_TERMS: usize = 32;
const PREFIX_MIN_CHARS: usize = 5;

/// Natural language becomes OR-joined tokens; a long token gets a prefix so
/// "deployment" still finds "deploy". The raw question never reaches MATCH.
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
    let terms: Vec<String> = tokens
        .into_iter()
        .map(|token| {
            if token.chars().count() >= PREFIX_MIN_CHARS {
                format!("{token}*")
            } else {
                format!("\"{token}\"")
            }
        })
        .collect();
    Some(terms.join(" OR "))
}

pub fn search(db: &Db, project_id: Option<i64>, question: &str, limit: u32) -> Result<Vec<Hit>> {
    match fts_query(question) {
        Some(query) => db.search_fts(project_id, &query, limit),
        None => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_natural_language() {
        assert_eq!(fts_query(""), None);
        assert_eq!(fts_query("   ...   "), None);
        let query = fts_query("How does the deploy check work?").unwrap();
        assert_eq!(query, "\"how\" OR \"does\" OR \"the\" OR deploy* OR check* OR \"work\"");
    }

    #[test]
    fn operators_become_plain_terms() {
        let query = fts_query("cats OR (dog) NEAR/2 \"x\"").unwrap();
        assert!(!query.contains('('));
        assert!(!query.contains('/'));
        assert_eq!(query.matches(" OR ").count(), 5);
        assert_eq!(query, "\"cats\" OR \"or\" OR \"dog\" OR \"near\" OR \"2\" OR \"x\"");
    }

    #[test]
    fn caps_the_terms() {
        let question = (0..80).map(|i| format!("word{i}")).collect::<Vec<_>>().join(" ");
        let query = fts_query(&question).unwrap();
        assert_eq!(query.matches(" OR ").count(), MAX_TERMS - 1);
    }
}
