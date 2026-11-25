use crate::db::Db;
use crate::embed::Embedder;
use crate::retrieve::{retrieve, RetrievalMode, RetrievalOptions};
use serde::{Deserialize, Serialize};
use std::time::Instant;

#[derive(Debug, Clone, Deserialize)]
pub struct EvalQuestion {
    pub id: String,
    pub question: String,
    #[serde(default)]
    pub history: Vec<String>,
    pub expected: Vec<String>,
    #[serde(default)]
    pub category: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct EvalSet {
    pub questions: Vec<EvalQuestion>,
}

#[derive(Debug, Clone, Serialize)]
pub struct CategoryScore {
    pub category: String,
    pub recall_at_5: f64,
    pub mrr: f64,
    pub count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct QuestionScore {
    pub id: String,
    pub found: usize,
    pub rank: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvalReport {
    pub questions: usize,
    pub recall_at_5: f64,
    pub mrr: f64,
    pub latency_p50_ms: u128,
    pub latency_p95_ms: u128,
    pub max_chunk_tokens: usize,
    pub per_category: Vec<CategoryScore>,
    pub per_question: Vec<QuestionScore>,
}

fn matches(hit_path: &str, expected: &[String]) -> bool {
    expected.iter().any(|e| {
        hit_path == e || hit_path.ends_with(e) || e.ends_with(hit_path)
    })
}

pub fn run_eval(
    db: &Db,
    embedder: &dyn Embedder,
    project_id: i64,
    set: &EvalSet,
    mode: RetrievalMode,
) -> Result<EvalReport, Box<dyn std::error::Error>> {
    let options = RetrievalOptions {
        mode,
        top_k: 5,
        graph: true,
        ..Default::default()
    };
    let mut recall = 0usize;
    let mut reciprocal = 0.0f64;
    let mut latencies: Vec<u128> = Vec::new();
    let mut groups: std::collections::BTreeMap<String, (usize, usize, f64)> =
        std::collections::BTreeMap::new();
    let mut per_question = Vec::new();

    for q in &set.questions {
        let started = Instant::now();
        let hits = retrieve(db, embedder, project_id, &q.question, &RetrievalOptions {
            history: q.history.clone(),
            ..options.clone()
        })?;
        latencies.push(started.elapsed().as_millis());
        let mut found = 0usize;
        let mut rank = None;
        for (i, hit) in hits.iter().enumerate() {
            if matches(&hit.chunk.rel_path, &q.expected) {
                found += 1;
                if rank.is_none() {
                    rank = Some(i + 1);
                }
            }
        }
        if found > 0 {
            recall += 1;
        }
        if let Some(r) = rank {
            reciprocal += 1.0 / r as f64;
        }
        per_question.push(QuestionScore {
            id: q.id.clone(),
            found,
            rank,
        });
        let entry = groups.entry(q.category.clone()).or_default();
        entry.0 += 1;
        if found > 0 {
            entry.1 += 1;
        }
        if let Some(r) = rank {
            entry.2 += 1.0 / r as f64;
        }
    }

    latencies.sort_unstable();
    let n = set.questions.len().max(1);
    let p50 = latencies.get(latencies.len() / 2).copied().unwrap_or(0);
    let p95 = latencies
        .get((latencies.len() * 95 / 100).min(latencies.len().saturating_sub(1)))
        .copied()
        .unwrap_or(0);
    let max_tokens: i64 = db
        .conn()
        .query_row("SELECT COALESCE(MAX(tokens),0) FROM chunks", [], |row| row.get(0))?;

    Ok(EvalReport {
        questions: n,
        recall_at_5: recall as f64 / n as f64,
        mrr: reciprocal / n as f64,
        latency_p50_ms: p50,
        latency_p95_ms: p95,
        max_chunk_tokens: max_tokens as usize,
        per_category: groups
            .into_iter()
            .map(|(category, (count, hit, rr))| CategoryScore {
                category,
                recall_at_5: hit as f64 / count as f64,
                mrr: rr / count as f64,
                count,
            })
            .collect(),
        per_question,
    })
}
