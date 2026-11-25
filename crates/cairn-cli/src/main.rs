use cairn_core::chat::{self, Provider};
#[cfg(feature = "candle-ref")]
use cairn_core::embed::CandleEmbedder;
use cairn_core::embed::{tokenizer_file, FakeEmbedder, OnnxEmbedder};
use cairn_core::eval::{self, EvalSet};
use cairn_core::retrieve::{retrieve, RetrievalMode, RetrievalOptions};
use cairn_core::{index_project, Chunker, Db, MAX_CHUNK_TOKENS};
use clap::{Parser, Subcommand};
use std::error::Error;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(name = "cairn-cli", about = "Risk-first spike: index, retrieve, evaluate")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Benchmark the candle reference embedder (needs candle-ref feature).
    #[cfg(feature = "candle-ref")]
    CandleBench {
        path: PathBuf,
        #[arg(long, default_value = "cairn-candle.db")]
        db: PathBuf,
        #[arg(long, default_value = "models")]
        model_dir: PathBuf,
    },
    /// Index a folder and report throughput.
    Index {
        path: PathBuf,
        #[arg(long, default_value = "cairn-spike.db")]
        db: PathBuf,
        #[arg(long, default_value = "models")]
        model_dir: PathBuf,
        /// Skip the 470 MB model download; use deterministic trigram vectors.
        #[arg(long)]
        fake: bool,
        #[arg(long, help = "use ORT dynamic int8 quantisation")]
        int8: bool,
    },
    /// Retrieve context for one question, optionally ask an OpenAI-compatible model.
    Ask {
        path: PathBuf,
        #[arg(long, default_value = "cairn-spike.db")]
        db: PathBuf,
        #[arg(short, long)]
        question: String,
        #[arg(long)]
        history: Vec<String>,
        #[arg(long, default_value = "models")]
        model_dir: PathBuf,
        #[arg(long)]
        fake: bool,
        #[arg(long)]
        base_url: Option<String>,
        #[arg(long)]
        model: Option<String>,
        #[arg(long)]
        api_key: Option<String>,
    },
    /// Run the golden set and emit a JSON report.
    Eval {
        path: PathBuf,
        #[arg(long, default_value = "cairn-spike.db")]
        db: PathBuf,
        #[arg(long, default_value = "fixtures/eval/questions.json")]
        set: PathBuf,
        #[arg(long, default_value = "models")]
        model_dir: PathBuf,
        #[arg(long)]
        fake: bool,
        #[arg(long, help = "use ORT dynamic int8 quantisation")]
        int8: bool,
        /// fts | vector | hybrid
        #[arg(long, default_value = "hybrid")]
        mode: String,
    },
    /// Alias for `index` that prints the spike acceptance numbers.
    Bench {
        path: PathBuf,
        #[arg(long, default_value = "cairn-spike.db")]
        db: PathBuf,
        #[arg(long, default_value = "models")]
        model_dir: PathBuf,
        #[arg(long)]
        fake: bool,
        #[arg(long, help = "use ORT dynamic int8 quantisation")]
        int8: bool,
    },
}

fn chunker_for(model_dir: &Path) -> Result<Chunker, Box<dyn Error>> {
    Ok(Chunker::from_file(tokenizer_file(model_dir)?, MAX_CHUNK_TOKENS)?)
}

fn main() -> Result<(), Box<dyn Error>> {
    let cli = Cli::parse();
    match cli.command {
        #[cfg(feature = "candle-ref")]
        Commands::CandleBench { path, db, model_dir } => {
            let db = Db::open(&db)?;
            let chunker = chunker_for(&model_dir)?;
            let embedder = CandleEmbedder::load(&model_dir)?;
            let stats = index_project(&db, &path, &chunker, &embedder, |_| {})?;
            let throughput = stats.chunks as f64 / (stats.elapsed_ms as f64 / 1000.0);
            println!("candle chunks/s: {throughput:.1}");
        }
        Commands::Index { path, db, model_dir, fake, .. } => {
            do_index(&path, &db, &model_dir, fake, false)?;
        }
        Commands::Bench { path, db, model_dir, fake, int8 } => {
            let s = do_index(&path, &db, &model_dir, fake, int8)?;
            let throughput = if s.elapsed_ms > 0 {
                s.chunks as f64 / (s.elapsed_ms as f64 / 1000.0)
            } else {
                0.0
            };
            println!("chunks/s: {throughput:.1}  (target >= 15)");
        }
        Commands::Ask {
            path,
            db,
            question,
            history,
            model_dir,
            fake,
            base_url,
            model,
            api_key,
        } => {
            do_ask(&path, &db, &question, &history, &model_dir, fake, base_url, model, api_key)?;
        }
        Commands::Eval { path, db, set, model_dir, fake, int8, mode } => {
            let mode = match mode.as_str() {
                "fts" => RetrievalMode::Fts,
                "vector" => RetrievalMode::Vector,
                _ => RetrievalMode::Hybrid,
            };
            do_eval(&path, &db, &set, &model_dir, fake, int8, mode)?;
        }
    }
    Ok(())
}

fn do_index(
    path: &Path,
    db_path: &Path,
    model_dir: &Path,
    fake: bool,
    int8: bool,
) -> Result<cairn_core::index::IndexStats, Box<dyn Error>> {
    let db = Db::open(db_path)?;
    let chunker = chunker_for(model_dir)?;
    let stats;
    if fake {
        stats = index_project(&db, path, &chunker, &FakeEmbedder::new(), |e| {
            let cairn_core::index::IndexEvent::File { rel_path, status } = e;
            eprintln!("{status}\t{rel_path}");
        })?;
    } else {
        let embedder = if int8 {
            OnnxEmbedder::load_quantized(model_dir)?
        } else {
            OnnxEmbedder::load(model_dir)?
        };
        stats = index_project(&db, path, &chunker, &embedder, |e| {
            let cairn_core::index::IndexEvent::File { rel_path, status } = e;
            eprintln!("{status}\t{rel_path}");
        })?;
    }
    println!("{}", serde_json::to_string_pretty(&stats)?);
    Ok(stats)
}

#[allow(clippy::too_many_arguments)]
fn do_ask(
    path: &Path,
    db_path: &Path,
    question: &str,
    history: &[String],
    model_dir: &Path,
    fake: bool,
    base_url: Option<String>,
    model: Option<String>,
    api_key: Option<String>,
) -> Result<(), Box<dyn Error>> {
    let db = Db::open(db_path)?;
    let project_id = db.ensure_project(path)?;
    let options = RetrievalOptions {
        top_k: 6,
        history: history.to_vec(),
        ..Default::default()
    };
    if fake {
        let hits = retrieve(&db, &FakeEmbedder::new(), project_id, question, &options)?;
        print_hits(&hits);
        return Ok(());
    }
    let embedder = OnnxEmbedder::load(model_dir)?;
    let hits = retrieve(&db, &embedder, project_id, question, &options)?;
    print_hits(&hits);
    if let (Some(base_url), Some(model)) = (base_url, model) {
        let provider = Provider {
            base_url,
            model,
            api_key,
        };
        let answer = chat::ask(&provider, question, &hits)?;
        println!("\n--- answer ---\n{}", answer.text);
        if answer.truncated {
            println!("[truncated]");
        }
        println!("citations: {:?}", answer.citations);
    }
    Ok(())
}

fn print_hits(hits: &[cairn_core::retrieve::RetrievalHit]) {
    for (i, hit) in hits.iter().enumerate() {
        println!(
            "[{}] {} ({}) score={:.4} vec={:.4} graph={}",
            i + 1,
            hit.chunk.rel_path,
            hit.chunk.locator,
            hit.score,
            hit.vector_score,
            hit.via_graph
        );
    }
}

fn do_eval(
    path: &Path,
    db_path: &Path,
    set_path: &Path,
    model_dir: &Path,
    fake: bool,
    int8: bool,
    mode: RetrievalMode,
) -> Result<(), Box<dyn Error>> {
    let db = Db::open(db_path)?;
    let project_id = db.ensure_project(path)?;
    let text = std::fs::read_to_string(set_path)?;
    let set: EvalSet = serde_json::from_str(&text)?;
    let report = if fake {
        eval::run_eval(&db, &FakeEmbedder::new(), project_id, &set, mode)?
    } else {
        let embedder = if int8 {
            OnnxEmbedder::load_quantized(model_dir)?
        } else {
            OnnxEmbedder::load(model_dir)?
        };
        eval::run_eval(&db, &embedder, project_id, &set, mode)?
    };
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
