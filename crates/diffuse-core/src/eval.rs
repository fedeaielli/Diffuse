use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::embed::Embedder;
use crate::error::Result;
use crate::retrieve::{self, SearchOptions};
use crate::settings::RetrievalMode;

#[derive(Debug, Clone, Deserialize)]
pub struct GoldenSet {
    pub questions: Vec<GoldenQuestion>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct GoldenQuestion {
    pub id: String,
    pub question: String,
    #[serde(default)]
    pub category: String,
    /// Relative paths that contain the answer. Empty marks an off-topic
    /// question: it is scored only in FTS mode, where the lexical filter can
    /// abstain. In hybrid and vector modes the model decides.
    #[serde(default)]
    pub expected: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct QuestionResult {
    pub id: String,
    pub question: String,
    pub expected: Vec<String>,
    pub retrieved: Vec<String>,
    pub rank: Option<usize>,
    pub abstained: bool,
    pub ms: u128,
}

#[derive(Debug, Clone, Serialize)]
pub struct EvalReport {
    pub k: u32,
    pub total: usize,
    pub recall: f32,
    pub mrr: f32,
    pub abstain_total: usize,
    pub abstain_correct: usize,
    /// Off-topic questions left out of the score because the model decides.
    pub skipped: usize,
    pub p50_ms: u128,
    pub p95_ms: u128,
    pub results: Vec<QuestionResult>,
}

pub fn run(
    db: &Db,
    scope: Option<i64>,
    golden: &GoldenSet,
    k: u32,
    mode: RetrievalMode,
    embedder: Option<&dyn Embedder>,
) -> Result<EvalReport> {
    let mut results = Vec::with_capacity(golden.questions.len());
    let mut reciprocal = 0.0f32;
    let mut found = 0usize;
    let mut abstain_total = 0usize;
    let mut abstain_correct = 0usize;
    let mut skipped = 0usize;
    let mut latencies: Vec<u128> = Vec::with_capacity(golden.questions.len());

    for question in &golden.questions {
        let started = Instant::now();
        let hits = retrieve::search(
            db,
            scope,
            &question.question,
            SearchOptions {
                mode,
                top_k: k,
                min_term_hits: 1,
                embedder,
            },
        )?;
        let elapsed = started.elapsed().as_millis();
        latencies.push(elapsed);
        let retrieved: Vec<String> = hits.iter().map(|hit| hit.rel_path.clone()).collect();

        if question.expected.is_empty() {
            // The lexical filter still abstains in FTS mode. In hybrid and
            // vector modes the vector list reaches the provider unfiltered, so
            // there is no retrieval-level verdict to score.
            let correct = hits.is_empty();
            if mode == RetrievalMode::Fts {
                abstain_total += 1;
                if correct {
                    abstain_correct += 1;
                }
            } else {
                skipped += 1;
            }
            results.push(QuestionResult {
                id: question.id.clone(),
                question: question.question.clone(),
                expected: Vec::new(),
                retrieved,
                rank: None,
                abstained: correct,
                ms: elapsed,
            });
            continue;
        }

        let rank = retrieved
            .iter()
            .position(|path| question.expected.iter().any(|want| want == path))
            .map(|index| index + 1);
        if let Some(rank) = rank {
            found += 1;
            reciprocal += 1.0 / rank as f32;
        }
        results.push(QuestionResult {
            id: question.id.clone(),
            question: question.question.clone(),
            expected: question.expected.clone(),
            retrieved,
            rank,
            abstained: false,
            ms: elapsed,
        });
    }

    latencies.sort_unstable();
    let percentile = |p: f32| -> u128 {
        if latencies.is_empty() {
            return 0;
        }
        let index = ((latencies.len() - 1) as f32 * p).round() as usize;
        latencies[index]
    };
    let answered = golden.questions.len() - abstain_total - skipped;
    Ok(EvalReport {
        k,
        total: golden.questions.len(),
        recall: if answered == 0 { 0.0 } else { found as f32 / answered as f32 },
        mrr: if answered == 0 { 0.0 } else { reciprocal / answered as f32 },
        abstain_total,
        abstain_correct,
        skipped,
        p50_ms: percentile(0.50),
        p95_ms: percentile(0.95),
        results,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::embed::FakeEmbedder;
    use crate::index::{index_project, IndexOptions};
    use crate::model::Project;
    use std::sync::atomic::AtomicBool;

    fn seed(db: &mut Db, root: &std::path::Path) -> Project {
        std::fs::write(
            root.join("deploy.md"),
            "The deploy script waits for the health check before switching traffic.",
        )
        .unwrap();
        std::fs::write(root.join("food.md"), "Basil and tomato make a simple sauce.").unwrap();
        let project = db.add_project(&root.canonicalize().unwrap(), "demo").unwrap();
        index_project(
            db,
            &project,
            &FakeEmbedder::new(),
            &IndexOptions::default(),
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        project
    }

    #[test]
    fn scores_paths_and_abstentions() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let root = dir.path().join("corpus");
        std::fs::create_dir(&root).unwrap();
        let project = seed(&mut db, &root);
        let embedder = FakeEmbedder::new();

        let golden = GoldenSet {
            questions: vec![
                GoldenQuestion {
                    id: "q1".into(),
                    question: "What does the deploy script wait for?".into(),
                    category: "deploy".into(),
                    expected: vec!["deploy.md".into()],
                },
                GoldenQuestion {
                    id: "q2".into(),
                    question: "tomato sauce".into(),
                    category: "food".into(),
                    expected: vec!["food.md".into()],
                },
                GoldenQuestion {
                    id: "q3".into(),
                    question: "chocolate cake".into(),
                    category: "abstain".into(),
                    expected: Vec::new(),
                },
            ],
        };
        let report = run(
            &db,
            Some(project.id),
            &golden,
            5,
            RetrievalMode::Hybrid,
            Some(&embedder),
        )
        .unwrap();
        assert_eq!(report.recall, 1.0);
        assert!(report.mrr > 0.0);
        assert_eq!(report.skipped, 1);
        assert_eq!(report.abstain_total, 0);
        assert_eq!(report.results[0].rank, Some(1));

        // FTS keeps the lexical abstention gate, so the off-topic question is
        // scored there instead of skipped.
        let fts = run(
            &db,
            Some(project.id),
            &golden,
            5,
            RetrievalMode::Fts,
            None,
        )
        .unwrap();
        assert_eq!(fts.abstain_total, 1);
        assert_eq!(fts.abstain_correct, 1);
        assert_eq!(fts.skipped, 0);
    }
}
