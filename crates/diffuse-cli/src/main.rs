use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::atomic::AtomicBool;

use diffuse_core::db::Db;
use diffuse_core::embed::{Embedder, FakeEmbedder};
use diffuse_core::eval::{self, GoldenSet};
use diffuse_core::index::{index_project, IndexOptions};
use diffuse_core::model::IndexProgress;
use diffuse_core::paths::checked_root;

struct Args {
    command: String,
    dir: Option<PathBuf>,
    db: Option<PathBuf>,
    set: Option<PathBuf>,
    name: Option<String>,
    k: u32,
    json: bool,
    fake: bool,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let mut iter = std::env::args().skip(1);
        let command = iter.next().ok_or("usage: diffuse-cli <index|eval> <dir> --db <path>")?;
        let mut args = Self {
            command,
            dir: None,
            db: None,
            set: None,
            name: None,
            k: 5,
            json: false,
            fake: false,
        };
        while let Some(arg) = iter.next() {
            let mut take = |name: &str| {
                iter.next().ok_or_else(|| format!("{name} needs a value"))
            };
            match arg.as_str() {
                "--db" => args.db = Some(take("--db")?.into()),
                "--set" => args.set = Some(take("--set")?.into()),
                "--name" => args.name = Some(take("--name")?),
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
        if args.command == "eval" && args.set.is_none() {
            return Err("eval needs --set <questions.json>".into());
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
    if !args.fake {
        return Err("only --fake is available until M2 adds the ONNX embedder".into());
    }
    let root = checked_root(args.dir.as_ref().unwrap()).map_err(|e| e.to_string())?;
    let db_path = args.db.as_ref().unwrap();
    let mut db = Db::open(db_path).map_err(|e| e.to_string())?;
    let name = args
        .name
        .clone()
        .or_else(|| root.file_name().map(|n| n.to_string_lossy().to_string()))
        .unwrap_or_else(|| "project".into());
    let project = db.add_project(&root, &name).map_err(|e| e.to_string())?;
    let embedder: Box<dyn Embedder> = Box::new(FakeEmbedder::new());

    match args.command.as_str() {
        "index" => {
            let report = index_project(
                &mut db,
                &project,
                embedder.as_ref(),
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
        "eval" => {
            index_project(
                &mut db,
                &project,
                embedder.as_ref(),
                &IndexOptions::default(),
                &AtomicBool::new(false),
                print_progress,
            )
            .map_err(|e| e.to_string())?;
            let golden: GoldenSet = serde_json::from_reader(
                std::fs::File::open(args.set.as_ref().unwrap()).map_err(|e| e.to_string())?,
            )
            .map_err(|e| e.to_string())?;
            let report = eval::run(&db, Some(project.id), &golden, args.k).map_err(|e| e.to_string())?;
            if args.json {
                println!("{}", serde_json::to_string(&report).map_err(|e| e.to_string())?);
            } else {
                println!(
                    "recall@{} {:.2}  mrr {:.2}  ({} questions, {} abstentions, {}/{} correct)",
                    report.k,
                    report.recall,
                    report.mrr,
                    report.total,
                    report.abstain_total,
                    report.abstain_correct,
                    report.abstain_total
                );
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
