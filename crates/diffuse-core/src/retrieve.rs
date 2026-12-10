use std::collections::{HashMap, HashSet};

use crate::db::Db;
use crate::embed::Embedder;
use crate::error::{Error, Result};
use crate::model::Hit;
use crate::settings::RetrievalMode;

const MAX_TERMS: usize = 32;
const PREFIX_MIN_CHARS: usize = 5;
/// Each list feeds RRF with its best 30 entries; a global chat merges one list
/// pair per project, as the spec requires.
const PER_LIST: u32 = 30;
const RRF_K: f32 = 60.0;
/// Six characters: five conflates "recipe" with "reciprocal", which let a
/// real off-topic vector hit pass the abstention filter.
const STEM_CHARS: usize = 6;
/// Two chunks per file keep one generated file from filling the whole prompt.
/// ponytail: fixed cap, no MMR; raise it if an eval question needs more chunks
/// from the same file.
const MAX_PER_FILE: usize = 2;
/// A file linked from a retrieved file is weakly relevant.
/// shortcut: fixed nudge, calibrate with eval when goldens disagree.
const LINK_BOOST: f32 = 0.001;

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

pub struct SearchOptions<'a> {
    pub mode: RetrievalMode,
    pub top_k: u32,
    pub min_term_hits: u32,
    pub embedder: Option<&'a dyn Embedder>,
}

/// Hybrid retrieval: the BM25 lists are filtered by the question's content
/// terms, the cosine lists are not, then both are merged with reciprocal rank
/// fusion. The model, not the lexical filter, decides when to abstain.
pub fn search(
    db: &Db,
    scope: Option<i64>,
    question: &str,
    opts: SearchOptions<'_>,
) -> Result<Vec<Hit>> {
    let projects: Vec<i64> = match scope {
        Some(id) => vec![id],
        None => db.projects()?.iter().map(|project| project.id).collect(),
    };
    if projects.is_empty() || opts.top_k == 0 {
        return Ok(Vec::new());
    }

    let terms = content_terms(question);
    let query_vector = if opts.mode != RetrievalMode::Fts {
        let embedder = opts
            .embedder
            .ok_or_else(|| Error::Message("embedding model is not loaded".into()))?;
        let vector = embedder.embed_query(question)?;
        let norm = vector.iter().map(|v| v * v).sum::<f32>().sqrt();
        if norm == 0.0 {
            None
        } else {
            Some((vector, norm))
        }
    } else {
        None
    };

    let mut lists: Vec<Vec<Hit>> = Vec::new();
    if opts.mode != RetrievalMode::Vector {
        if let Some(query) = fts_query(question) {
            for project in &projects {
                let mut hits = db.search_fts(Some(*project), &query, PER_LIST)?;
                retain_content_terms(&mut hits, &terms, opts.min_term_hits);
                lists.push(hits);
            }
        }
    }
    if let Some((query, query_norm)) = &query_vector {
        let embedder = opts.embedder.expect("checked above");
        for project in &projects {
            let rows = db.vector_rows(*project, embedder.model_id(), embedder.dim())?;
            let mut hits: Vec<Hit> = rows
                .iter()
                .filter_map(|row| {
                    if row.norm == 0.0 {
                        return None;
                    }
                    let dot = row
                        .values
                        .iter()
                        .zip(query)
                        .map(|(a, b)| a * b)
                        .sum::<f32>();
                    let mut hit = row.hit.clone();
                    hit.score = dot / (query_norm * row.norm);
                    Some(hit)
                })
                .collect();
            hits.sort_by(|a, b| b.score.total_cmp(&a.score));
            hits.truncate(PER_LIST as usize);
            lists.push(hits);
        }
    }

    let mut merged: HashMap<i64, (f32, Hit)> = HashMap::new();
    for list in lists {
        for (rank, hit) in list.into_iter().enumerate() {
            let score = 1.0 / (RRF_K + rank as f32 + 1.0);
            merged
                .entry(hit.chunk_id)
                .and_modify(|(total, _)| *total += score)
                .or_insert((score, hit));
        }
    }
    let mut hits: Vec<Hit> = merged
        .into_values()
        .map(|(score, mut hit)| {
            hit.score = score;
            hit
        })
        .collect();
    sort_hits(&mut hits);
    apply_link_boost(db, &projects, &mut hits)?;
    sort_hits(&mut hits);
    Ok(diversify(hits, opts.top_k))
}

fn sort_hits(hits: &mut [Hit]) {
    hits.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.chunk_id.cmp(&b.chunk_id))
    });
}

/// A linked file is a weak signal for the question that found the source.
fn apply_link_boost(db: &Db, projects: &[i64], hits: &mut [Hit]) -> Result<()> {
    for project in projects {
        for (source, target) in db.link_edges(*project)? {
            if !hits.iter().any(|hit| hit.project_id == *project && hit.rel_path == source) {
                continue;
            }
            for hit in hits.iter_mut() {
                if hit.project_id == *project && hit.rel_path == target {
                    hit.score += LINK_BOOST;
                }
            }
        }
    }
    Ok(())
}

/// Keeps the best chunk of each file first. Only when distinct files do not
/// fill the budget are the remaining chunks used, so a one-file project keeps
/// all of its context.
fn diversify(hits: Vec<Hit>, top_k: u32) -> Vec<Hit> {
    let mut counts: HashMap<(i64, String), usize> = HashMap::new();
    let mut kept = Vec::with_capacity(hits.len());
    let mut overflow = Vec::new();
    for hit in hits {
        let key = (hit.project_id, hit.rel_path.clone());
        let count = counts.entry(key).or_default();
        if *count < MAX_PER_FILE {
            *count += 1;
            kept.push(hit);
        } else {
            overflow.push(hit);
        }
    }
    kept.extend(overflow);
    kept.truncate(top_k as usize);
    kept
}

/// Stopword-free, accent-folded, six-character stems. Used on the FTS list
/// only: a lexical hit that shares no content term with the question is noise,
/// while a cosine hit is left for the model to judge.
pub fn content_terms(question: &str) -> Vec<String> {
    let folded = fold(question);
    let mut terms: Vec<String> = Vec::new();
    for raw in folded.split(|c: char| !(c.is_alphanumeric() || c == '_')) {
        if raw.chars().count() < 2 || STOPWORDS.contains(&raw) {
            continue;
        }
        let stem: String = raw.chars().take(STEM_CHARS).collect();
        if !terms.contains(&stem) {
            terms.push(stem);
        }
    }
    terms
}

fn retain_content_terms(hits: &mut Vec<Hit>, terms: &[String], min_hits: u32) {
    if min_hits == 0 {
        return;
    }
    if terms.is_empty() {
        hits.clear();
        return;
    }
    let wanted: HashSet<&str> = terms.iter().map(String::as_str).collect();
    hits.retain(|hit| {
        let text = fold(&hit.text);
        let mut matched: HashSet<String> = HashSet::new();
        for word in text.split(|c: char| !c.is_alphanumeric()) {
            if word.is_empty() {
                continue;
            }
            let stem: String = word.chars().take(STEM_CHARS).collect();
            // FTS already matched "deploy*" against "deployment"; do not undo
            // that here when the question used the shorter word.
            if wanted.contains(stem.as_str())
                || wanted.iter().any(|term| {
                    term.chars().count() >= PREFIX_MIN_CHARS && stem.starts_with(term)
                })
            {
                matched.insert(stem);
            }
        }
        matched.len() as u32 >= min_hits
    });
}

fn fold(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' => 'e',
            'ì' | 'í' | 'î' | 'ï' | 'ī' | 'į' => 'i',
            'ñ' | 'ń' => 'n',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ý' | 'ÿ' => 'y',
            'ß' => 's',
            _ => c,
        })
        .collect()
}

/// Deliberately short: this list only decides abstention, it does not stem or
/// rank. `ponytail: LRU-free static stoplists; grow them if an eval question
/// abstains on a function word.`
const STOPWORDS: &[&str] = &[
    // English
    "a", "an", "and", "are", "as", "at", "be", "been", "but", "by", "can", "could", "did", "do",
    "does", "for", "from", "had", "has", "have", "he", "her", "here", "his", "how", "i", "if",
    "in", "into", "is", "it", "its", "me", "my", "no", "not", "of", "on", "or", "our", "should",
    "so", "than", "that", "the", "their", "them", "then", "there", "these", "they", "this",
    "those", "to", "was", "we", "were", "what", "when", "where", "which", "who", "why", "will",
    "with", "would", "you", "your",
    // Italian
    "ad", "al", "alla", "alle", "anche", "che", "chi", "ci", "come", "con", "cosa", "cui", "da",
    "dal", "dalla", "dei", "del", "della", "delle", "di", "dove", "e", "è", "era", "essere",
    "gli", "ha", "hai", "hanno", "ho", "i", "il", "in", "la", "le", "lo", "ma", "mi", "ne",
    "nel", "nella", "noi", "non", "o", "per", "perché", "più", "quale", "quali", "quando",
    "quanta", "quanto", "quella", "quelle", "quelli", "quello", "questa", "queste", "questi",
    "questo", "se", "si", "sono", "su", "sul", "sulla", "tra", "tu", "un", "una", "uno", "vi",
    "voi",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chunk::ChunkOptions;
    use crate::embed::FakeEmbedder;
    use crate::index::{index_project, IndexOptions};
    use std::sync::atomic::AtomicBool;

    #[test]
    fn sanitizes_natural_language() {
        assert_eq!(fts_query(""), None);
        assert_eq!(fts_query("   ...   "), None);
        let query = fts_query("How does the deploy check work?").unwrap();
        assert_eq!(
            query,
            "\"how\" OR \"does\" OR \"the\" OR deploy* OR check* OR \"work\""
        );
    }

    #[test]
    fn operators_become_plain_terms() {
        let query = fts_query("cats OR (dog) NEAR/2 \"x\"").unwrap();
        assert!(!query.contains('('));
        assert!(!query.contains('/'));
        assert_eq!(query.matches(" OR ").count(), 5);
        assert_eq!(
            query,
            "\"cats\" OR \"or\" OR \"dog\" OR \"near\" OR \"2\" OR \"x\""
        );
    }

    #[test]
    fn caps_the_terms() {
        let question = (0..80).map(|i| format!("word{i}")).collect::<Vec<_>>().join(" ");
        let query = fts_query(&question).unwrap();
        assert_eq!(query.matches(" OR ").count(), MAX_TERMS - 1);
    }

    #[test]
    fn content_terms_fold_and_stem() {
        assert_eq!(
            content_terms("Come funziona la revisione del budget?"),
            vec!["funzio", "revisi", "budget"]
        );
        assert_eq!(content_terms("What is it?"), Vec::<String>::new());
    }

    #[test]
    fn a_shared_stem_prefix_is_not_a_content_hit() {
        let hit = || {
            vec![crate::model::Hit {
                chunk_id: 1,
                text: "The lists use reciprocal rank fusion.".into(),
                locator: "L1–1".into(),
                project_id: 1,
                rel_path: "arch.md".into(),
                project_name: "demo".into(),
                score: 1.0,
            }]
        };
        let mut off_topic = hit();
        retain_content_terms(&mut off_topic, &content_terms("chocolate cake recipe"), 1);
        assert!(off_topic.is_empty(), "\"recipe\" must not match \"reciprocal\"");

        let mut on_topic = hit();
        retain_content_terms(&mut on_topic, &content_terms("rank fusion"), 1);
        assert_eq!(on_topic.len(), 1);
    }

    #[test]
    fn a_prefix_match_survives_the_content_filter() {
        let mut hits = vec![Hit {
            chunk_id: 1,
            text: "Read the deployment checklist before release.".into(),
            locator: "L1–1".into(),
            project_id: 1,
            rel_path: "runbook.md".into(),
            project_name: "demo".into(),
            score: 1.0,
        }];
        retain_content_terms(&mut hits, &content_terms("deploy"), 1);
        assert_eq!(hits.len(), 1);
    }

    fn hit(chunk_id: i64, rel_path: &str, project_id: i64) -> Hit {
        Hit {
            chunk_id,
            text: "text".into(),
            locator: "L1".into(),
            project_id,
            rel_path: rel_path.into(),
            project_name: "demo".into(),
            score: 1.0,
        }
    }

    #[test]
    fn a_dominant_file_does_not_crowd_out_other_files() {
        let mut hits: Vec<Hit> = (1..9).map(|id| hit(id, "generated.ts", 1)).collect();
        hits.push(hit(9, "package.json", 1));
        let kept = diversify(hits, 3);
        assert_eq!(kept.len(), 3);
        assert_eq!(kept.iter().filter(|h| h.rel_path == "generated.ts").count(), 2);
        assert_eq!(kept[2].rel_path, "package.json");
    }

    #[test]
    fn a_one_file_project_backfills_its_chunks() {
        let hits: Vec<Hit> = (1..5).map(|id| hit(id, "single.md", 1)).collect();
        let kept = diversify(hits, 3);
        assert_eq!(
            kept.iter().map(|h| h.chunk_id).collect::<Vec<_>>(),
            vec![1, 2, 3]
        );
    }

    #[test]
    fn the_same_path_in_two_projects_counts_separately() {
        let hits = vec![hit(1, "a.md", 1), hit(2, "a.md", 1), hit(3, "a.md", 2)];
        assert_eq!(diversify(hits, 3).len(), 3);
    }

    #[test]
    fn linked_files_get_a_small_ranking_boost() {
        let dir = tempfile::tempdir().unwrap();
        let (mut db, project) = seed(dir.path());
        db.set_links(project.id, "deploy.md", &["food".into()]).unwrap();
        let mut hits = vec![hit(1, "deploy.md", project.id), hit(2, "food.md", project.id)];
        hits[0].score = 0.02;
        hits[1].score = 0.0195;
        apply_link_boost(&db, &[project.id], &mut hits).unwrap();
        assert!(hits[1].score > hits[0].score);
    }

    fn seed(dir: &std::path::Path) -> (Db, crate::model::Project) {
        let root = dir.join("corpus");
        std::fs::create_dir(&root).unwrap();
        std::fs::write(
            root.join("deploy.md"),
            "The deploy script waits for the health check before switching traffic.",
        )
        .unwrap();
        std::fs::write(root.join("food.md"), "Basil and tomato make a simple sauce.").unwrap();
        let mut db = Db::open(&dir.join("test.db")).unwrap();
        let project = db.add_project(&root.canonicalize().unwrap(), "demo").unwrap();
        index_project(
            &mut db,
            &project,
            &FakeEmbedder::new(),
            &IndexOptions {
                chunks: ChunkOptions::default(),
                ..Default::default()
            },
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap();
        (db, project)
    }

    #[test]
    fn hybrid_finds_the_source_and_lets_the_model_abstain() {
        let dir = tempfile::tempdir().unwrap();
        let (db, project) = seed(dir.path());
        let embedder = FakeEmbedder::new();

        let hits = search(
            &db,
            Some(project.id),
            "What does the deploy script wait for?",
            SearchOptions {
                mode: RetrievalMode::Hybrid,
                top_k: 2,
                min_term_hits: 1,
                embedder: Some(&embedder),
            },
        )
        .unwrap();
        assert_eq!(hits[0].rel_path, "deploy.md");

        let off_topic = search(
            &db,
            Some(project.id),
            "chocolate cake recipe",
            SearchOptions {
                mode: RetrievalMode::Hybrid,
                top_k: 2,
                min_term_hits: 1,
                embedder: Some(&embedder),
            },
        )
        .unwrap();
        // The lexical filter no longer empties the vector list: the provider
        // sees the hits and decides whether it can answer.
        assert!(!off_topic.is_empty());
    }

    #[test]
    fn a_global_search_merges_two_projects() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = Db::open(&dir.path().join("test.db")).unwrap();
        let embedder = FakeEmbedder::new();
        let mut projects = Vec::new();
        for (name, text) in [
            ("alpha", "The deploy waits for the health check."),
            ("beta", "The deploy rollback restores the previous build."),
        ] {
            let root = dir.path().join(name);
            std::fs::create_dir(&root).unwrap();
            std::fs::write(root.join("deploy.md"), text).unwrap();
            let project = db.add_project(&root.canonicalize().unwrap(), name).unwrap();
            index_project(
                &mut db,
                &project,
                &embedder,
                &IndexOptions::default(),
                &AtomicBool::new(false),
                |_| {},
            )
            .unwrap();
            projects.push(project.id);
        }
        let hits = search(
            &db,
            None,
            "deploy",
            SearchOptions {
                mode: RetrievalMode::Hybrid,
                top_k: 5,
                min_term_hits: 1,
                embedder: Some(&embedder),
            },
        )
        .unwrap();
        for project in projects {
            assert!(
                hits.iter().any(|hit| hit.project_id == project),
                "project {project} missing from the global merge"
            );
        }
    }

    #[test]
    fn fts_needs_no_model_and_vector_needs_one() {
        let dir = tempfile::tempdir().unwrap();
        let (db, project) = seed(dir.path());
        let hits = search(
            &db,
            Some(project.id),
            "deploy health",
            SearchOptions {
                mode: RetrievalMode::Fts,
                top_k: 2,
                min_term_hits: 1,
                embedder: None,
            },
        )
        .unwrap();
        assert_eq!(hits[0].rel_path, "deploy.md");

        let missing = search(
            &db,
            Some(project.id),
            "deploy health",
            SearchOptions {
                mode: RetrievalMode::Vector,
                top_k: 2,
                min_term_hits: 1,
                embedder: None,
            },
        );
        assert!(missing.is_err());
    }
}
