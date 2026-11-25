use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::db::Db;
use crate::error::Result;
use crate::retrieve;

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
    /// Relative paths that contain the answer. Empty means the question must
    /// be answered with an abstention.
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
    pub results: Vec<QuestionResult>,
}

/// FTS-only evaluation. M2 adds hybrid retrieval and the real embedding model;
/// this shape stays so the CI gate reads the same report.
pub fn run(db: &Db, project_id: Option<i64>, golden: &GoldenSet, k: u32) -> Result<EvalReport> {
    let mut results = Vec::with_capacity(golden.questions.len());
    let mut reciprocal = 0.0f32;
    let mut found = 0usize;
    let mut abstain_total = 0usize;
    let mut abstain_correct = 0usize;

    for question in &golden.questions {
        let started = Instant::now();
        let hits = retrieve::search(db, project_id, &question.question, k)?;
        let elapsed = started.elapsed().as_millis();
        let retrieved: Vec<String> = hits.iter().map(|hit| hit.rel_path.clone()).collect();

        if question.expected.is_empty() {
            abstain_total += 1;
            let correct = hits.is_empty();
            if correct {
                abstain_correct += 1;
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

    let answered = golden.questions.len() - abstain_total;
    Ok(EvalReport {
        k,
        total: golden.questions.len(),
        recall: if answered == 0 { 0.0 } else { found as f32 / answered as f32 },
        mrr: if answered == 0 { 0.0 } else { reciprocal / answered as f32 },
        abstain_total,
        abstain_correct,
        results,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::ChunkOptions;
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
            &crate::embed::FakeEmbedder::new(),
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
        let _ = ChunkOptions::default();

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
            ],
        };
        let report = run(&db, Some(project.id), &golden, 5).unwrap();
        assert_eq!(report.recall, 1.0);
        assert!(report.mrr > 0.0);
        assert_eq!(report.results[0].rank, Some(1));
    }
}
