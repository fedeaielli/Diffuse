use crate::db::Db;
use crate::embed::{EmbedError, Embedder};
use crate::model::ChunkRow;
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, thiserror::Error)]
pub enum RetrieveError {
    #[error("db: {0}")]
    Db(#[from] crate::db::DbError),
    #[error("embed: {0}")]
    Embed(#[from] EmbedError),
}

pub type Result<T> = std::result::Result<T, RetrieveError>;

#[derive(Debug, Clone)]
pub struct RetrievalOptions {
    pub top_k: usize,
    /// Previous user turns, most recent last. Concatenated with the current
    /// question so "e il secondo?" still finds the first answer's source.
    pub history: Vec<String>,
    pub graph: bool,
    pub fts_limit: usize,
    pub vector_limit: usize,
}

impl Default for RetrievalOptions {
    fn default() -> Self {
        Self {
            top_k: 6,
            history: Vec::new(),
            graph: true,
            fts_limit: 50,
            vector_limit: 50,
        }
    }
}

#[derive(Debug, Clone)]
pub struct RetrievalHit {
    pub chunk: ChunkRow,
    pub score: f64,
    pub vector_score: f32,
    pub fts_rank: Option<f64>,
    pub via_graph: bool,
}

/// FTS5 has no Italian stemmer. Sanitise to word tokens, OR them (implicit AND
/// returns zero for a natural-language question), and prefix long tokens so
/// `fattur*` reaches fattura/fatture/fatturazione.
pub fn sanitize_fts_query(query: &str) -> String {
    let mut seen = HashSet::new();
    let mut terms: Vec<String> = Vec::new();
    let mut current = String::new();
    for c in query.chars() {
        if c.is_alphanumeric() || c == '_' {
            current.push(c);
        } else if !current.is_empty() {
            push_term(&mut terms, &mut seen, &current);
            current.clear();
        }
    }
    if !current.is_empty() {
        push_term(&mut terms, &mut seen, &current);
    }
    terms.truncate(32);
    terms.join(" OR ")
}

fn push_term(terms: &mut Vec<String>, seen: &mut HashSet<String>, token: &str) {
    let token = token.to_lowercase();
    if token.len() < 2 || !seen.insert(token.clone()) {
        return;
    }
    if token.chars().count() >= 5 {
        terms.push(format!("{token}*"));
    } else {
        terms.push(format!("\"{token}\""));
    }
}

fn cosine(a: &[f32], na: f32, b: &[f32], nb: f32) -> f32 {
    if a.len() != b.len() || na <= 0.0 || nb <= 0.0 {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    dot / (na * nb)
}

pub fn retrieve(
    db: &Db,
    embedder: &dyn Embedder,
    project_id: i64,
    question: &str,
    options: &RetrievalOptions,
) -> Result<Vec<RetrievalHit>> {
    let mut full_question = question.to_string();
    if let Some(previous) = options.history.last() {
        full_question = format!("{previous}\n{question}");
    }
    let query_vec = embedder.embed(&[full_question], true)?.remove(0);
    let query_norm = query_vec.iter().map(|x| x * x).sum::<f32>().sqrt();

    let vectors = db.load_vectors(project_id, embedder.model_id(), embedder.dim())?;
    let mut score_map: BTreeMap<i64, f32> = BTreeMap::new();
    for (id, vec, norm) in &vectors {
        score_map.insert(*id, cosine(&query_vec, query_norm, vec, *norm));
    }

    let mut by_score: Vec<(i64, f32)> = score_map.iter().map(|(id, s)| (*id, *s)).collect();
    by_score.sort_by(|a, b| b.1.total_cmp(&a.1));
    let ranks: Vec<(i64, usize)> = by_score
        .into_iter()
        .take(options.vector_limit)
        .enumerate()
        .map(|(i, (id, _))| (id, i))
        .collect();

    let fts = sanitize_fts_query(question);
    let fts_ranks: Vec<(i64, usize)> = if fts.is_empty() {
        Vec::new()
    } else {
        db.fts_search(&fts, options.fts_limit)?
            .into_iter()
            .enumerate()
            .map(|(i, (id, _))| (id, i))
            .collect()
    };

    let mut fused: BTreeMap<i64, f64> = BTreeMap::new();
    for (id, rank) in &ranks {
        *fused.entry(*id).or_default() += 1.0 / (60.0 + *rank as f64);
    }
    for (id, rank) in &fts_ranks {
        *fused.entry(*id).or_default() += 1.0 / (60.0 + *rank as f64);
    }
    let mut scored: Vec<(i64, f64)> = fused.into_iter().collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    scored.truncate(options.top_k);
    let mut order: Vec<i64> = scored.into_iter().map(|(id, _)| id).collect();

    let mut via_graph: HashSet<i64> = HashSet::new();
    if options.graph {
        let file_ids: Vec<i64> = db
            .fetch_chunks(&order)?
            .into_iter()
            .take(3)
            .map(|c| c.file_id)
            .collect();
        let neighbors = db.linked_file_ids(project_id, &file_ids)?;
        let neighbor_chunks = db.chunk_ids_for_files(&neighbors)?;
        let mut best: Vec<(i64, f32)> = neighbor_chunks
            .iter()
            .filter_map(|id| score_map.get(id).map(|s| (*id, *s)))
            .collect();
        best.sort_by(|a, b| b.1.total_cmp(&a.1));
        let existing: HashSet<i64> = order.iter().copied().collect();
        for (id, _) in best.into_iter().take(2) {
            if existing.contains(&id) {
                continue;
            }
            order.push(id);
            via_graph.insert(id);
        }
    }

    let rows = db.fetch_chunks(&order)?;
    let mut hits: Vec<RetrievalHit> = rows
        .into_iter()
        .map(|chunk| RetrievalHit {
            vector_score: score_map.get(&chunk.id).copied().unwrap_or(0.0),
            fts_rank: fts_ranks
                .iter()
                .find(|(id, _)| *id == chunk.id)
                .map(|(_, rank)| 1.0 / (60.0 + *rank as f64)),
            score: 0.0,
            via_graph: via_graph.contains(&chunk.id),
            chunk,
        })
        .collect();
    for hit in &mut hits {
        hit.score = hit.vector_score as f64 + hit.fts_rank.unwrap_or(0.0);
    }
    hits.sort_by(|a, b| b.score.total_cmp(&a.score));
    Ok(hits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fts_query_is_or_joined_and_prefixed() {
        assert_eq!(
            sanitize_fts_query("Che cos'è la fatturazione elettronica?"),
            "\"che\" OR \"cos\" OR \"è\" OR \"la\" OR fatturazione* OR elettronica*"
        );
    }

    #[test]
    fn operators_cannot_break_match() {
        let q = sanitize_fts_query("\"fattura\" AND OR NOT * ( )");
        assert!(!q.contains('(') && !q.contains(')'));
        assert!(!q.contains("AND") && !q.contains("NOT"));
        assert!(q.contains("fattura*"));
    }
}
