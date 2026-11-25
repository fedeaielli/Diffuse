use cairn_core::{
    Chunker, Db, FileView, IndexEvent, IndexStats, OnnxEmbedder, ProjectRow, RetrievalHit,
    RetrievalOptions, MAX_CHUNK_TOKENS,
};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

static CANCEL_INDEX: AtomicBool = AtomicBool::new(false);
static CANCEL_CHAT: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Serialize)]
struct IndexDone {
    cancelled: bool,
    chunks: usize,
    scanned: usize,
    indexed: usize,
    skipped: usize,
    no_text: usize,
    errors: usize,
}

#[tauri::command]
fn ping() -> String {
    "cairn".into()
}

fn app_data(app: &AppHandle) -> Result<PathBuf, String> {
    app.path()
        .app_data_dir()
        .map_err(|e| e.to_string())
}

fn db(app: &AppHandle) -> Result<Db, String> {
    let root = app_data(app)?;
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    Db::open(root.join("cairn.db")).map_err(|e| e.to_string())
}

fn model_dir(app: &AppHandle) -> PathBuf {
    std::env::var_os("CAIRN_MODEL_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| app_data(app).unwrap_or_default().join("models"))
}

/// One ORT session shared by ask and index. A clone is handed out so the
/// mutex is never held during embedding or indexing; eviction only runs when
/// no index is active, so a question never waits for the whole index pass.
struct EmbedderHolder {
    slot: Mutex<Option<(Arc<OnnxEmbedder>, Instant)>>,
    dir: PathBuf,
    idle: Duration,
    active: AtomicUsize,
}

fn should_evict(active: usize, idle_for: Duration, limit: Duration) -> bool {
    active == 0 && idle_for >= limit
}

impl EmbedderHolder {
    fn new(dir: PathBuf, idle: Duration) -> Self {
        Self {
            slot: Mutex::new(None),
            dir,
            idle,
            active: AtomicUsize::new(0),
        }
    }

    fn from_app(app: &AppHandle) -> Self {
        let idle_secs = std::env::var("CAIRN_EMBEDDER_IDLE_SECS")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
            .unwrap_or(300);
        Self::new(model_dir(app), Duration::from_secs(idle_secs))
    }

    fn get(&self) -> Result<Arc<OnnxEmbedder>, String> {
        let mut slot = self.slot.lock().map_err(|e| e.to_string())?;
        if let Some((embedder, last_used)) = slot.as_mut() {
            *last_used = Instant::now();
            return Ok(embedder.clone());
        }
        let embedder = Arc::new(OnnxEmbedder::load(&self.dir).map_err(|e| e.to_string())?);
        *slot = Some((embedder.clone(), Instant::now()));
        Ok(embedder)
    }

    fn evict_if_idle(&self) {
        let stale = {
            let Ok(slot) = self.slot.lock() else { return };
            slot.as_ref()
                .is_some_and(|(_, last)| should_evict(self.active.load(Ordering::Relaxed), last.elapsed(), self.idle))
        };
        if stale {
            if let Ok(mut slot) = self.slot.lock() {
                *slot = None;
            }
            cairn_core::embed::trim_heap();
        }
    }
}

fn chunker(dir: &Path) -> Result<Chunker, String> {
    let tokenizer = cairn_core::embed::tokenizer_file(dir).map_err(|e| e.to_string())?;
    Chunker::from_file(tokenizer, MAX_CHUNK_TOKENS).map_err(|e| e.to_string())
}

/// The dialog runs in Rust, so the frontend never supplies an arbitrary path.
/// These checks are defence in depth, not the primary boundary.
fn safe_project_root(input: impl AsRef<Path>) -> Result<PathBuf, String> {
    let root = fs::canonicalize(input).map_err(|e| e.to_string())?;
    if !root.is_dir() {
        return Err("not a directory".into());
    }
    let lower = root.to_string_lossy().to_lowercase().replace('\\', "/");
    let forbidden = [
        "/", "/etc", "/usr", "/bin", "/sbin", "/proc", "/sys", "/dev", "/boot", "/run",
        "/var/lib", "/var/log", "c:/windows", "c:/program files",
        "c:/program files (x86)", "c:/system volume information",
    ];
    if forbidden
        .iter()
        .any(|f| lower == *f || lower.starts_with(&format!("{f}/")))
        || root.parent().is_none()
    {
        return Err("system directory cannot be a project".into());
    }
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from);
    if let Some(home) = home {
        let home = fs::canonicalize(&home).unwrap_or(home);
        if root == home {
            return Err("the home directory itself cannot be a project".into());
        }
        if let Ok(rel) = root.strip_prefix(&home) {
            if rel.components().next().is_some_and(|c| {
                c.as_os_str().to_string_lossy().starts_with('.')
            }) {
                return Err("hidden home directory cannot be a project".into());
            }
        }
    }
    Ok(root)
}

#[tauri::command]
async fn pick_project(app: AppHandle) -> Result<Option<ProjectRow>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(path) = app.dialog().file().blocking_pick_folder() else {
        return Ok(None);
    };
    register_project(&app, PathBuf::from(path.to_string())).map(Some)
}

fn register_project(app: &AppHandle, path: impl AsRef<Path>) -> Result<ProjectRow, String> {
    let root = safe_project_root(path)?;
    let database = db(app)?;
    let id = database.ensure_project(&root).map_err(|e| e.to_string())?;
    database
        .projects()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "project not found".to_string())
}

/// Citation previews come from the DB; opening a file does not. Canonicalise
/// and require the result to stay inside the selected project root.
fn safe_open_path(database: &Db, project_id: i64, rel_path: &str) -> Result<PathBuf, String> {
    let root = database
        .projects()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|p| p.id == project_id)
        .map(|p| PathBuf::from(p.path))
        .ok_or_else(|| "project not found".to_string())?;
    let target = fs::canonicalize(root.join(rel_path)).map_err(|e| e.to_string())?;
    if !target.starts_with(&root) {
        return Err("path is outside the project".into());
    }
    Ok(target)
}

#[tauri::command]
fn open_path(app: AppHandle, project_id: i64, rel_path: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let target = safe_open_path(&db(&app)?, project_id, &rel_path)?;
    app.opener()
        .open_path(target.to_string_lossy().into_owned(), Option::<String>::None)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn list_projects(app: AppHandle) -> Result<Vec<ProjectRow>, String> {
    db(&app)?.projects().map_err(|e| e.to_string())
}

#[tauri::command]
fn list_files(app: AppHandle, project_id: i64) -> Result<Vec<FileView>, String> {
    db(&app)?.files(project_id).map_err(|e| e.to_string())
}

#[tauri::command]
async fn index_project(app: AppHandle, project_id: i64) -> Result<IndexStats, String> {
    let database = db(&app)?;
    let root = database
        .projects()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|p| p.id == project_id)
        .map(|p| PathBuf::from(p.path))
        .ok_or_else(|| "project not found".to_string())?;
    let chunker = chunker(&model_dir(&app))?;
    let holder = app.state::<Arc<EmbedderHolder>>().inner().clone();
    let embedder = holder.get()?;
    holder.active.fetch_add(1, Ordering::Relaxed);
    CANCEL_INDEX.store(false, Ordering::Relaxed);

    tauri::async_runtime::spawn_blocking(move || {
        let emitter = app.clone();
        let result = cairn_core::index_project_cancellable(
            &database,
            &root,
            &chunker,
            embedder.as_ref(),
            |event: IndexEvent| {
                let _ = emitter.emit("index://progress", event);
            },
            || CANCEL_INDEX.load(Ordering::Relaxed),
        );
        holder.active.fetch_sub(1, Ordering::Relaxed);
        let done = result.as_ref().ok().map(|s| IndexDone {
            cancelled: s.cancelled,
            chunks: s.chunks,
            scanned: s.scanned,
            indexed: s.indexed,
            skipped: s.skipped,
            no_text: s.no_text,
            errors: s.errors,
        });
        let _ = emitter.emit("index://done", done);
        result
    })
    .await
    .map_err(|e| e.to_string())?
    .map_err(|e| e.to_string())
}

#[tauri::command]
fn cancel_index() {
    CANCEL_INDEX.store(true, Ordering::Relaxed);
}

#[derive(Debug, Clone, Serialize)]
pub struct Citation {
    pub number: usize,
    pub rel_path: String,
    pub locator: String,
    pub preview: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct AskResult {
    pub text: String,
    pub citations: Vec<Citation>,
}

fn citations(hits: &[RetrievalHit]) -> Vec<Citation> {
    hits.iter()
        .enumerate()
        .map(|(i, h)| Citation {
            number: i + 1,
            rel_path: h.chunk.rel_path.clone(),
            locator: h.chunk.locator.clone(),
            preview: h.chunk.text.chars().take(600).collect(),
        })
        .collect()
}

#[tauri::command]
async fn ask(app: AppHandle, project_id: i64, question: String) -> Result<AskResult, String> {
    let holder = app.state::<Arc<EmbedderHolder>>().inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let database = db(&app)?;
        let embedder = holder.get()?;
        let options = RetrievalOptions {
            top_k: 6,
            min_term_hits: 1,
            ..Default::default()
        };
        let hits = cairn_core::retrieve(&database, embedder.as_ref(), project_id, &question, &options)
            .map_err(|e| e.to_string())?;
        let refs = citations(&hits);
        let base_url = std::env::var("CAIRN_BASE_URL").ok();
        let model = std::env::var("CAIRN_MODEL").ok();
        let text = if hits.is_empty() {
            "Non ho trovato nulla nei documenti indicizzati.".to_string()
        } else if let (Some(base_url), Some(model)) = (base_url, model) {
            let provider = cairn_core::chat::Provider {
                base_url,
                model,
                api_key: std::env::var("CAIRN_API_KEY").ok(),
            };
            cairn_core::chat::ask(&provider, &question, &hits)
                .map_err(|e| e.to_string())?
                .text
        } else {
            // No provider configured yet: show the retrieved sources so the
            // vertical slice can be verified without a cloud or local LLM.
            format!("Sources only (no provider configured):\n\n{}", cairn_core::chat::build_context(&hits))
        };
        Ok(AskResult {
            text,
            citations: refs,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Ollama's OpenAI-compatible endpoint cannot set num_ctx per request; if the
/// provider counted far fewer tokens than we sent, the start was truncated.
fn prompt_warning(actual: u64, expected: u64) -> Option<String> {
    if actual * 10 < expected * 7 {
        Some(format!(
            "Provider saw {actual} prompt tokens, expected ~{expected}: context may be truncated (num_ctx too small)."
        ))
    } else {
        None
    }
}

#[derive(Debug, Clone, Serialize)]
struct ChatDone {
    text: String,
    citations: Vec<Citation>,
    citations_validated: bool,
    truncated: bool,
    prompt_tokens: Option<u64>,
    warning: Option<String>,
}

#[tauri::command]
fn cancel_chat() {
    CANCEL_CHAT.store(true, Ordering::Relaxed);
}

#[tauri::command]
async fn chat_stream(app: AppHandle, project_id: i64, question: String) -> Result<(), String> {
    let holder = app.state::<Arc<EmbedderHolder>>().inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _ = app.emit("chat://status", "loading model");
        let database = db(&app)?;
        let embedder = holder.get()?;
        let _ = app.emit("chat://status", "retrieving");
        let hits = cairn_core::retrieve(
            &database,
            embedder.as_ref(),
            project_id,
            &question,
            &RetrievalOptions {
                top_k: 6,
                min_term_hits: 1,
                ..Default::default()
            },
        )
        .map_err(|e| e.to_string())?;
        CANCEL_CHAT.store(false, Ordering::Relaxed);
        let base_url = std::env::var("CAIRN_BASE_URL").ok();
        let model = std::env::var("CAIRN_MODEL").ok();
        let (text, used_numbers, validated, truncated, prompt_tokens) = if hits.is_empty() {
            (
                "Non ho trovato nulla nei documenti indicizzati.".to_string(),
                Vec::new(),
                false,
                false,
                None,
            )
        } else if let (Some(base_url), Some(model)) = (base_url, model) {
            let provider = cairn_core::chat::Provider {
                base_url,
                model,
                api_key: std::env::var("CAIRN_API_KEY").ok(),
            };
            let emitter = app.clone();
            let thinking = app.clone();
            let result = cairn_core::chat::stream(
                &provider,
                &question,
                &hits,
                |delta| {
                    let _ = emitter.emit("chat://token", delta);
                },
                |delta| {
                    let _ = thinking.emit("chat://reasoning", delta);
                },
                || CANCEL_CHAT.load(Ordering::Relaxed),
            )
            .map_err(|e| e.to_string())?;
            let _ = app.emit("chat://reasoning_done", result.reasoning.len());
            (
                result.text,
                result.citations,
                result.citations_validated,
                result.truncated,
                result.prompt_tokens,
            )
        } else {
            let text = format!(
                "Sources only (no provider configured):\n\n{}",
                cairn_core::chat::build_context(&hits)
            );
            let _ = app.emit("chat://token", text.as_str());
            (text, Vec::new(), false, false, None)
        };
        let expected = cairn_core::chat::estimate_prompt_tokens(&question, &hits);
        let warning = prompt_tokens.and_then(|actual| prompt_warning(actual, expected));
        let all = citations(&hits);
        let used: Vec<Citation> = all
            .into_iter()
            .filter(|c| used_numbers.contains(&c.number))
            .collect();
        let _ = app.emit(
            "chat://done",
            ChatDone {
                text,
                citations: used,
                citations_validated: validated,
                truncated,
                prompt_tokens,
                warning,
            },
        );
        Ok::<(), String>(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontend_project_paths_are_confined() {
        assert!(safe_project_root("/").is_err());
        assert!(safe_project_root("/etc").is_err());
        assert!(safe_project_root("/usr/lib").is_err());
        assert!(safe_project_root("/definitely/not/here").is_err());
        let home = std::env::var_os("HOME").unwrap();
        assert!(safe_project_root(&home).is_err());
        let hidden = PathBuf::from(&home).join(".ssh");
        fs::create_dir_all(&hidden).unwrap();
        assert!(safe_project_root(&hidden).is_err());
        let dir = std::env::temp_dir().join("cairn-path-test");
        fs::create_dir_all(&dir).unwrap();
        assert!(safe_project_root(&dir).is_ok());
        fs::remove_dir(dir).unwrap();
    }

    #[test]
    #[ignore = "loads the real 1 GB model; manual concurrency probe"]
    fn concurrent_requests_share_one_embedder() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../models");
        let holder = Arc::new(EmbedderHolder::new(dir, Duration::from_secs(300)));
        let (left, right) = (holder.clone(), holder.clone());
        let a = std::thread::spawn(move || left.get().unwrap());
        let b = std::thread::spawn(move || right.get().unwrap());
        assert!(Arc::ptr_eq(&a.join().unwrap(), &b.join().unwrap()));
    }

    #[test]
    fn silent_prompt_truncation_is_warned() {
        assert!(prompt_warning(200, 1000).is_some());
        assert!(prompt_warning(484, 505).is_none());
    }

    #[test]
    fn idle_eviction_never_fires_during_indexing() {
        let idle = Duration::from_secs(300);
        assert!(!should_evict(1, Duration::from_secs(600), idle));
        assert!(!should_evict(0, Duration::from_secs(10), idle));
        assert!(should_evict(0, Duration::from_secs(301), idle));
    }

    #[cfg(unix)]
    #[test]
    fn open_path_rejects_symlinks_and_traversal() {
        let dir = std::env::temp_dir().join("cairn-open-test");
        let inner = dir.join("docs");
        fs::create_dir_all(&inner).unwrap();
        fs::write(inner.join("a.md"), "ok").unwrap();
        std::os::unix::fs::symlink("/etc/passwd", inner.join("escape.md")).unwrap();
        let db = Db::in_memory().unwrap();
        let id = db.ensure_project(&dir).unwrap();
        assert!(safe_open_path(&db, id, "docs/a.md").is_ok());
        assert!(safe_open_path(&db, id, "docs/escape.md").is_err());
        assert!(safe_open_path(&db, id, "../../etc/passwd").is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_log::Builder::default().build())
        .invoke_handler(tauri::generate_handler![
            ping,
            pick_project,
            list_projects,
            list_files,
            index_project,
            cancel_index,
            open_path,
            ask,
            chat_stream,
            cancel_chat
        ])
        .setup(|app| {
            app.manage(Arc::new(EmbedderHolder::from_app(app.handle())));
            let holder = app.handle().state::<Arc<EmbedderHolder>>().inner().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(10));
                holder.evict_if_idle();
            });
            let window = app.get_webview_window("main").expect("main window");
            window.show()?;
            if let Ok(path) = std::env::var("CAIRN_MEASURE_PROJECT") {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Ok(project) = register_project(&handle, path) {
                        let ask_handle = handle.clone();
                        let ask_id = project.id;
                        if std::env::var_os("CAIRN_MEASURE_CONCURRENT").is_some() {
                            tauri::async_runtime::spawn(async move {
                                tauri::async_runtime::spawn_blocking(|| {
                                    std::thread::sleep(Duration::from_secs(3))
                                })
                                .await
                                .ok();
                                let _ = ask(ask_handle, ask_id, "Qual è il formato XML?".into()).await;
                            });
                        }
                        let _ = index_project(handle, project.id).await;
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run Cairn");
}
