use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use diffuse_core::db::Db;
use diffuse_core::embed::{ensure_model, Embedder, FakeEmbedder, FastEmbedder};
use diffuse_core::eval::{self, GoldenSet};
use diffuse_core::index::{index_project, IndexOptions};
use diffuse_core::model::IndexProgress;
use diffuse_core::paths::{checked_root, models_dir};
use diffuse_core::settings::RetrievalMode;

struct Args {
    command: String,
    dir: Option<PathBuf>,
    db: Option<PathBuf>,
    set: Option<PathBuf>,
    models: PathBuf,
    model_file: Option<PathBuf>,
    name: Option<String>,
    k: u32,
    mode: RetrievalMode,
    json: bool,
    fake: bool,
}

impl Args {
    fn parse() -> Result<Self, String> {
        Self::parse_from(std::env::args().skip(1))
    }

    fn parse_from<I: IntoIterator<Item = String>>(values: I) -> Result<Self, String> {
        let mut iter = values.into_iter();
        let command = iter.next().ok_or("usage: diffuse-cli <index|eval|bench> <dir> --db <path>")?;
        let mut args = Self {
            command,
            dir: None,
            db: None,
            set: None,
            models: models_dir(),
            model_file: None,
            name: None,
            k: 5,
            mode: RetrievalMode::Hybrid,
            json: false,
            fake: false,
        };
        while let Some(arg) = iter.next() {
            let mut take = |name: &str| iter.next().ok_or_else(|| format!("{name} needs a value"));
            match arg.as_str() {
                "--db" => args.db = Some(take("--db")?.into()),
                "--set" => args.set = Some(take("--set")?.into()),
                "--models" => args.models = take("--models")?.into(),
                "--model-file" => args.model_file = Some(take("--model-file")?.into()),
                "--name" => args.name = Some(take("--name")?),
                "--mode" => {
                    args.mode = match take("--mode")?.as_str() {
                        "fts" => RetrievalMode::Fts,
                        "vector" => RetrievalMode::Vector,
                        "hybrid" => RetrievalMode::Hybrid,
                        other => return Err(format!("unknown mode: {other}")),
                    }
                }
                "--k" => args.k = take("--k")?.parse().map_err(|_| "--k must be a number")?,
                "--json" => args.json = true,
                "--fake" => args.fake = true,
                other if other.starts_with("--") => {
                    return Err(format!("unknown flag: {other}"));
                }
                other => args.dir = Some(other.into()),
            }
        }
        if args.dir.is_none() {
            return Err("missing <dir>".into());
        }
        if args.db.is_none() {
            return Err("missing --db".into());
        }
        if matches!(args.command.as_str(), "eval" | "bench") && args.set.is_none() {
            return Err(format!("{} needs --set <questions.json>", args.command));
        }
        Ok(args)
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("diffuse-cli: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args = Args::parse()?;
    let root = checked_root(args.dir.as_ref().unwrap()).map_err(|e| e.to_string())?;
    let db_path = args.db.as_ref().unwrap();
    let mut db = Db::open(db_path).map_err(|e| e.to_string())?;
    let name = args
        .name
        .clone()
        .or_else(|| root.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_else(|| "project".into());
    let project = db.add_project(&root, &name).map_err(|e| e.to_string())?;

    let fake;
    let fast;
    let embedder: &dyn Embedder = if args.fake {
        fake = FakeEmbedder::new();
        &fake
    } else {
        let model_path = ensure_model(
            &args.models,
            args.model_file.as_deref(),
            print_model_progress,
        )
        .map_err(|e| e.to_string())?;
        eprintln!("model: {}", model_path.display());
        fast = FastEmbedder::load(&args.models, 4).map_err(|e| e.to_string())?;
        &fast
    };

    match args.command.as_str() {
        "index" => {
            let report = index_project(
                &mut db,
                &project,
                embedder,
                &IndexOptions::default(),
                &AtomicBool::new(false),
                print_progress,
            )
            .map_err(|e| e.to_string())?;
            if args.json {
                println!(
                    "{}",
                    serde_json::json!({
                        "project": { "id": project.id, "name": project.name },
                        "files_seen": report.files_seen,
                        "files_indexed": report.files_indexed,
                        "files_skipped": report.files_skipped,
                        "files_failed": report.files_failed,
                        "chunks": report.chunks,
                        "cancelled": report.cancelled,
                    })
                );
            } else {
                println!("project: {} (id {})", project.name, project.id);
                println!(
                    "files: {} seen, {} indexed, {} skipped, {} failed",
                    report.files_seen,
                    report.files_indexed,
                    report.files_skipped,
                    report.files_failed
                );
                println!("chunks: {}", db.chunk_count(project.id).map_err(|e| e.to_string())?);
            }
        }
        "eval" | "bench" => {
            index_project(
                &mut db,
                &project,
                embedder,
                &IndexOptions::default(),
                &AtomicBool::new(false),
                print_progress,
            )
            .map_err(|e| e.to_string())?;
            let golden: GoldenSet = serde_json::from_reader(
                std::fs::File::open(args.set.as_ref().unwrap()).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            let report = eval::run(&db, Some(project.id), &golden, args.k, args.mode, Some(embedder))
                .map_err(|e| e.to_string())?;
            if args.command == "bench" {
                println!(
                    "p50 {} ms  p95 {} ms  ({} questions, {} chunks)",
                    report.p50_ms,
                    report.p95_ms,
                    report.total,
                    db.chunk_count(project.id).map_err(|e| e.to_string())?
                );
            } else if args.json {
                println!("{}", serde_json::to_string(&report).map_err(|e| e.to_string())?);
            } else {
                let scored = report.total - report.skipped - report.abstain_total;
                if report.abstain_total > 0 {
                    println!(
                        "recall@{} {:.2}  mrr {:.2}  p50 {} ms  p95 {} ms  ({} scored, {} abstentions, {}/{} correct)",
                        report.k,
                        report.recall,
                        report.mrr,
                        report.p50_ms,
                        report.p95_ms,
                        scored,
                        report.abstain_total,
                        report.abstain_correct,
                        report.abstain_total
                    );
                } else {
                    println!(
                        "recall@{} {:.2}  mrr {:.2}  p50 {} ms  p95 {} ms  ({} scored, {} off-topic skipped)",
                        report.k,
                        report.recall,
                        report.mrr,
                        report.p50_ms,
                        report.p95_ms,
                        scored,
                        report.skipped
                    );
                }
                for result in &report.results {
                    if result.rank.is_none() && !result.expected.is_empty() {
                        println!("miss {}: {}", result.id, result.question);
                    }
                }
            }
        }
        other => return Err(format!("unknown command: {other}")),
    }
    Ok(())
}

fn print_progress(progress: IndexProgress) {
    if progress.total == 0 || progress.done + 1 == progress.total || progress.done % 25 == 0 {
        eprintln!("{}/{} {}", progress.done + 1, progress.total, progress.file);
    }
}

fn print_model_progress(done: u64, total: Option<u64>) {
    let mib = done / (1024 * 1024);
    let finished = total.is_some_and(|total| done >= total);
    if !finished && (mib == 0 || mib % 16 != 0) {
        return;
    }
    match total {
        Some(total) => eprintln!("model: {mib}/{} MiB", total / (1024 * 1024)),
        None => eprintln!("model: {mib} MiB"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bench_needs_a_question_set() {
        let missing = ["bench".into(), "corpus".into(), "--db".into(), "x.db".into()];
        assert!(Args::parse_from(missing).is_err());

        let args = Args::parse_from([
            "bench".into(),
            "corpus".into(),
            "--db".into(),
            "x.db".into(),
            "--set".into(),
            "q.json".into(),
            "--fake".into(),
        ])
        .unwrap();
        assert_eq!(args.command, "bench");
        assert!(args.fake);
    }
}
