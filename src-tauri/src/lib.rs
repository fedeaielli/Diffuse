use cairn_core::{
    ChatRow, Chunker, Citation, Db, FileView, IndexEvent, IndexStats, MessageRow, NewMessage,
    OnnxEmbedder, ProjectRow, RetrievalHit, RetrievalOptions, Settings, VectorCache,
    MAX_CHUNK_TOKENS,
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

impl From<&IndexStats> for IndexDone {
    fn from(s: &IndexStats) -> Self {
        Self {
            cancelled: s.cancelled,
            chunks: s.chunks,
            scanned: s.scanned,
            indexed: s.indexed,
            skipped: s.skipped,
            no_text: s.no_text,
            errors: s.errors,
        }
    }
}

/// One index run at a time per process. Two concurrent runs could orphan each
/// other's rows (each computes orphans from its own `keep` list).
static INDEX_RUNNING: AtomicBool = AtomicBool::new(false);

struct IndexGate;

impl Drop for IndexGate {
    fn drop(&mut self) {
        INDEX_RUNNING.store(false, Ordering::SeqCst);
    }
}

fn acquire_index_gate(wait: Duration) -> Result<IndexGate, String> {
    let deadline = Instant::now() + wait;
    loop {
        if !INDEX_RUNNING.swap(true, Ordering::SeqCst) {
            return Ok(IndexGate);
        }
        if Instant::now() >= deadline {
            return Err("another index run is still active".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

struct WatcherHandle {
    _debouncer: notify_debouncer_full::Debouncer<
        notify_debouncer_full::notify::RecommendedWatcher,
        notify_debouncer_full::RecommendedCache,
    >,
}

#[derive(Default)]
struct WatcherHolder(Mutex<Option<(i64, WatcherHandle)>>);

impl WatcherHolder {
    /// idempotent: the UI re-selects the project after every index run.
    fn restart(&self, app: &AppHandle, project_id: Option<i64>) -> Result<(), String> {
        let mut slot = self.0.lock().map_err(|e| e.to_string())?;
        if slot.as_ref().map(|(id, _)| *id) == project_id {
            return Ok(());
        }
        *slot = None;
        tauri_plugin_log::log::info!("watcher stopped");
        let Some(project_id) = project_id else {
            return Ok(());
        };
        let root = db(app)?
            .project_path(project_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "project not found".to_string())?;
        let root = PathBuf::from(root);
        let (tx, rx) = std::sync::mpsc::channel::<()>();
        let handle = app.clone();
        let worker_root = root.clone();
        std::thread::spawn(move || watch_loop(handle, worker_root, rx));
        let mut debouncer = notify_debouncer_full::new_debouncer(
            Duration::from_millis(500),
            None,
            move |result: notify_debouncer_full::DebounceEventResult| {
                if result.is_ok() {
                    let _ = tx.send(());
                }
            },
        )
        .map_err(|e| e.to_string())?;
        debouncer
            .watch(
                &root,
                notify_debouncer_full::notify::RecursiveMode::Recursive,
            )
            .map_err(|e| e.to_string())?;
        *slot = Some((
            project_id,
            WatcherHandle {
                _debouncer: debouncer,
            },
        ));
        tauri_plugin_log::log::info!("watching {}", root.display());
        Ok(())
    }
}

/// Debounced events arrive already coalesced; the worker runs the normal
/// incremental pass (unchanged files are hash-skipped, so only the touched
/// files are re-embedded). The channel ends when the debouncer is dropped,
/// which is how a project switch stops the loop.
/// ponytail: the recursive watch also watches ignored dirs (node_modules,
/// .git); indexing filters them, but inotify pressure stays. Per-directory
/// watches or polling if a real project hits the watch limit.
fn watch_loop(app: AppHandle, root: PathBuf, rx: std::sync::mpsc::Receiver<()>) {
    while rx.recv().is_ok() {
        while rx.try_recv().is_ok() {}
        tauri_plugin_log::log::info!("watcher event");
        let settings = load_settings(&app);
        if settings.index.watcher_paused {
            continue;
        }
        // A long manual run already indexed the tree; skipping is correct.
        let Ok(_gate) = acquire_index_gate(Duration::from_secs(30)) else {
            continue;
        };
        match index_incremental(&app, &root, &settings) {
            Ok(stats) => {
                let _ = app.emit("index://done", IndexDone::from(&stats));
            }
            Err(e) => tauri_plugin_log::log::warn!("watcher index failed: {e}"),
        }
    }
}

fn index_incremental(
    app: &AppHandle,
    root: &Path,
    settings: &Settings,
) -> Result<IndexStats, String> {
    let database = db(app)?;
    let project_id = database.ensure_project(root).map_err(|e| e.to_string())?;
    let chunker = chunker_for(app)?;
    let options = index_options(app, settings, project_id);
    let holder = app.state::<Arc<EmbedderHolder>>().inner().clone();
    let embedder = holder.get()?;
    holder.active.fetch_add(1, Ordering::Relaxed);
    let emitter = app.clone();
    let result = cairn_core::index_project_with(
        &database,
        root,
        &chunker,
        embedder.as_ref(),
        &options,
        |event: IndexEvent| {
            let _ = emitter.emit("index://progress", event);
        },
        || false,
    )
    .map_err(|e| e.to_string());
    holder.active.fetch_sub(1, Ordering::Relaxed);
    result
}

#[tauri::command]
fn watch_project(app: AppHandle, project_id: Option<i64>) -> Result<(), String> {
    let holder = app.state::<Arc<WatcherHolder>>().inner().clone();
    holder.restart(&app, project_id)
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

fn config_dir(app: &AppHandle) -> PathBuf {
    app.path()
        .app_config_dir()
        .unwrap_or_else(|_| app_data(app).unwrap_or_default())
}

fn load_settings(app: &AppHandle) -> Settings {
    Settings::load(&Settings::path(&config_dir(app)))
}

const KEYRING_SERVICE: &str = "cairn";
const KEYRING_USER: &str = "api-key";
/// Session-only fallback when the OS keyring is unavailable. Never written to
/// disk; cleared when the process exits.
static SESSION_KEY: Mutex<Option<String>> = Mutex::new(None);

fn keyring_entry() -> Option<keyring::Entry> {
    if keyring::Entry::store_status().is_err() {
        return None;
    }
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_USER).ok()
}

fn session_key() -> Option<String> {
    SESSION_KEY.lock().ok().and_then(|slot| slot.clone())
}

#[derive(Debug, Clone, Serialize)]
struct SecretState {
    set: bool,
    /// `keyring`, `session`, `env` or `none`; the UI only ever shows this.
    backend: String,
}

fn secret_state() -> SecretState {
    let backend = if keyring_entry()
        .and_then(|entry| entry.get_password().ok())
        .is_some_and(|key| !key.is_empty())
    {
        "keyring"
    } else if session_key().is_some_and(|key| !key.is_empty()) {
        "session"
    } else if std::env::var("CAIRN_API_KEY").is_ok_and(|key| !key.is_empty()) {
        "env"
    } else {
        "none"
    };
    SecretState {
        set: backend != "none",
        backend: backend.into(),
    }
}

fn api_key() -> Option<String> {
    keyring_entry()
        .and_then(|entry| entry.get_password().ok())
        .or_else(session_key)
        .or_else(|| std::env::var("CAIRN_API_KEY").ok())
        .filter(|key| !key.is_empty())
}

/// Env vars win over the file so the CLI/measurement runs stay reproducible.
fn provider(app: &AppHandle) -> Option<cairn_core::chat::Provider> {
    let settings = load_settings(app);
    let base_url = std::env::var("CAIRN_BASE_URL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or(settings.provider.base_url);
    let model = std::env::var("CAIRN_MODEL")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or(settings.provider.model);
    if base_url.trim().is_empty() || model.trim().is_empty() {
        return None;
    }
    Some(cairn_core::chat::Provider {
        base_url,
        model,
        api_key: api_key(),
    })
}

fn vision_options(
    app: &AppHandle,
    settings: &Settings,
    project_id: i64,
) -> Option<cairn_core::VisionOptions> {
    let model = settings.provider.vision_model.trim();
    if model.is_empty() {
        return None;
    }
    let mut provider = provider(app)?;
    if !settings.vision.allows(project_id, &provider.base_url) {
        return None;
    }
    provider.model = model.to_string();
    Some(cairn_core::VisionOptions::new(provider, 120))
}

fn index_options(app: &AppHandle, settings: &Settings, project_id: i64) -> cairn_core::IndexOptions {
    cairn_core::IndexOptions {
        max_file_size_mb: settings.index.max_file_size_mb,
        exclude: settings.index.exclude.clone(),
        vision: vision_options(app, settings, project_id),
    }
}

#[tauri::command]
fn vision_status(app: AppHandle, project_id: i64) -> Result<bool, String> {
    let settings = load_settings(&app);
    Ok(vision_options(&app, &settings, project_id).is_some())
}

#[tauri::command]
fn vision_consent(app: AppHandle, project_id: i64, accepted: bool) -> Result<bool, String> {
    let mut settings = load_settings(&app);
    let key = project_id.to_string();
    if accepted {
        if settings.provider.vision_model.trim().is_empty() {
            return Err("set a vision model first".into());
        }
        let provider = provider(&app).ok_or("configure the provider first")?;
        let host = cairn_core::settings::host_key(&provider.base_url)
            .ok_or("invalid provider base URL")?;
        settings.vision.enabled = true;
        settings.vision.consent.insert(key, host);
    } else {
        settings.vision.consent.remove(&key);
    }
    settings.clamp();
    settings
        .save(&Settings::path(&config_dir(&app)))
        .map_err(|e| e.to_string())?;
    Ok(vision_options(&app, &settings, project_id).is_some())
}

fn retrieval_options(settings: &Settings) -> RetrievalOptions {
    RetrievalOptions {
        mode: settings.retrieval.mode,
        top_k: settings.effective_top_k(),
        graph: settings.retrieval.expand_neighbors,
        min_term_hits: 1,
        ..Default::default()
    }
}

fn chat_options(settings: &Settings) -> cairn_core::chat::ChatOptions {
    let mut options = cairn_core::chat::ChatOptions::system_or_default(
        &settings.generation.system_prompt,
        settings.generation.temperature,
        settings.effective_max_out(),
    );
    options.timeout_secs = settings.advanced.timeout_secs;
    options.merge_system = settings.advanced.merge_system;
    options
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

/// Index-time chunker: size and overlap come from settings, capped by the
/// model's real ceiling inside `Chunker`.
fn chunker_for(app: &AppHandle) -> Result<Chunker, String> {
    let settings = load_settings(app);
    let tokenizer = cairn_core::embed::tokenizer_file(&model_dir(app)).map_err(|e| e.to_string())?;
    Chunker::from_file(tokenizer, settings.advanced.chunk_size)
        .map(|c| c.with_overlap(settings.advanced.chunk_overlap))
        .map_err(|e| e.to_string())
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
    let chunker = chunker_for(&app)?;
    let settings = load_settings(&app);
    let options = index_options(&app, &settings, project_id);
    let holder = app.state::<Arc<EmbedderHolder>>().inner().clone();
    let embedder = holder.get()?;
    holder.active.fetch_add(1, Ordering::Relaxed);
    CANCEL_INDEX.store(false, Ordering::Relaxed);

    tauri::async_runtime::spawn_blocking(move || {
        let _gate = acquire_index_gate(Duration::from_secs(30))?;
        let emitter = app.clone();
        let result = cairn_core::index_project_with(
            &database,
            &root,
            &chunker,
            embedder.as_ref(),
            &options,
            |event: IndexEvent| {
                let _ = emitter.emit("index://progress", event);
            },
            || CANCEL_INDEX.load(Ordering::Relaxed),
        )
        .map_err(|e| e.to_string());
        holder.active.fetch_sub(1, Ordering::Relaxed);
        let done = result.as_ref().ok().map(IndexDone::from);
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
pub struct AskResult {
    pub text: String,
    pub citations: Vec<Citation>,
}

fn citations(hits: &[RetrievalHit]) -> Vec<Citation> {
    hits.iter()
        .enumerate()
        .map(|(i, h)| Citation {
            number: i + 1,
            chunk_id: h.chunk.id,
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
        let settings = load_settings(&app);
        let cache = app.state::<Arc<VectorCache>>().inner().clone();
        let hits = cairn_core::retrieve_cached(
            &database,
            embedder.as_ref(),
            project_id,
            &question,
            &retrieval_options(&settings),
            &cache,
        )
        .map_err(|e| e.to_string())?;
        let chunker = chunker(&model_dir(&app))?;
        let chat = chat_options(&settings);
        let budget = cairn_core::chat::source_budget(
            chunker.tokenizer(),
            settings.effective_context(),
            settings.effective_max_out(),
            &chat.system,
        );
        let (hits, _) = cairn_core::chat::allocate(hits, chunker.tokenizer(), &question, budget);
        let refs = citations(&hits);
        let text = if hits.is_empty() {
            "Non ho trovato nulla nei documenti indicizzati.".to_string()
        } else if let Some(provider) = provider(&app) {
            cairn_core::chat::ask_with(&provider, &question, &hits, &chat)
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
    chat_id: i64,
    message_id: i64,
    text: String,
    citations: Vec<Citation>,
    citations_validated: bool,
    incomplete: bool,
    truncated: bool,
    prompt_tokens: Option<u64>,
    completion_tokens: Option<u64>,
    warning: Option<String>,
}

#[tauri::command]
fn cancel_chat() {
    CANCEL_CHAT.store(true, Ordering::Relaxed);
}

#[cfg(test)]
mod chat_title_tests {
    use super::chat_title;

    #[test]
    fn chat_title_is_short_and_single_line() {
        assert_eq!(chat_title("  e il secondo?\nseconda riga"), "e il secondo?");
        assert_eq!(chat_title("   "), "New chat");
        let long = "parola ".repeat(20);
        let title = chat_title(&long);
        assert!(title.chars().count() <= 60);
        assert!(!title.ends_with(' '));
        assert!(long.starts_with(&title));
    }
}

/// First line of the question, cut on a word boundary. A chat is named after
/// the question that created it; the user can rename it afterwards.
fn chat_title(question: &str) -> String {
    let line = question.lines().next().unwrap_or("").trim();
    if line.chars().count() <= 60 {
        return if line.is_empty() { "New chat".into() } else { line.into() };
    }
    let mut title: String = line.chars().take(60).collect();
    if let Some(cut) = title.rfind(' ') {
        title.truncate(cut);
    }
    title
}

/// One question end to end: retrieve, allocate, stream, persist. Both send and
/// regenerate go through here, so the stored turn always matches what the UI
/// showed. The assistant row is written empty up front: a failed or cancelled
/// stream leaves an `incomplete` turn instead of losing it.
fn run_chat(
    app: &AppHandle,
    project_id: i64,
    chat_id: Option<i64>,
    question: String,
    append_user: bool,
) -> Result<i64, String> {
    let database = db(app)?;
    let chat_id = match chat_id {
        Some(id) => id,
        None => database
            .create_chat(project_id, &chat_title(&question))
            .map_err(|e| e.to_string())?,
    };
    // The id reaches the UI before the slow part: even a failed first
    // question must show up in the sidebar as an incomplete chat.
    let _ = app.emit("chat://started", chat_id);
    let mut history = database
        .recent_user_texts(chat_id, 3)
        .map_err(|e| e.to_string())?;
    if !append_user {
        // Regenerate: the last stored user turn is the current question.
        history.pop();
    }
    if append_user {
        database
            .append_message(
                chat_id,
                &NewMessage {
                    role: "user",
                    text: &question,
                    citations: &[],
                    citations_validated: false,
                    incomplete: false,
                    reasoning: "",
                    tokens_in: None,
                    tokens_out: None,
                },
            )
            .map_err(|e| e.to_string())?;
    }
    let message_id = database
        .append_message(
            chat_id,
            &NewMessage {
                role: "assistant",
                text: "",
                citations: &[],
                citations_validated: false,
                incomplete: true,
                reasoning: "",
                tokens_in: None,
                tokens_out: None,
            },
        )
        .map_err(|e| e.to_string())?;

    let _ = app.emit("chat://status", "loading model");
    let holder = app.state::<Arc<EmbedderHolder>>().inner().clone();
    let embedder = holder.get()?;
    let _ = app.emit("chat://status", "retrieving");
    let settings = load_settings(app);
    let mut options = retrieval_options(&settings);
    options.history = history;
    let cache = app.state::<Arc<VectorCache>>().inner().clone();
    let hits = cairn_core::retrieve_cached(
        &database,
        embedder.as_ref(),
        project_id,
        &question,
        &options,
        &cache,
    )
    .map_err(|e| e.to_string())?;
    let chunker = chunker(&model_dir(app))?;
    let chat = chat_options(&settings);
    let budget = cairn_core::chat::source_budget(
        chunker.tokenizer(),
        settings.effective_context(),
        settings.effective_max_out(),
        &chat.system,
    );
    let retrieved = hits.len();
    let (hits, used) = cairn_core::chat::allocate(hits, chunker.tokenizer(), &question, budget);
    let _ = app.emit(
        "chat://budget",
        serde_json::json!({
            "used": used,
            "budget": budget,
            "chunks": hits.len(),
            "dropped": retrieved - hits.len(),
            "context": settings.effective_context(),
            "max_out": settings.effective_max_out(),
        }),
    );
    CANCEL_CHAT.store(false, Ordering::Relaxed);
    let (text, used_numbers, validated, truncated, prompt_tokens, reasoning) = if hits.is_empty() {
        (
            "Non ho trovato nulla nei documenti indicizzati.".to_string(),
            Vec::new(),
            false,
            false,
            None,
            String::new(),
        )
    } else if let Some(provider) = provider(app) {
        let emitter = app.clone();
        let thinking = app.clone();
        let result = cairn_core::chat::stream(
            &provider,
            &question,
            &hits,
            &chat,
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
            result.reasoning,
        )
    } else {
        let text = format!(
            "Sources only (no provider configured):\n\n{}",
            cairn_core::chat::build_context(&hits)
        );
        let _ = app.emit("chat://token", text.as_str());
        // The fallback text lists every source, so every chip is real.
        (
            text,
            (1..=hits.len()).collect(),
            false,
            false,
            None,
            String::new(),
        )
    };
    let cancelled = CANCEL_CHAT.load(Ordering::Relaxed);
    let incomplete = truncated || cancelled;
    let expected = cairn_core::chat::estimate_prompt_tokens(chunker.tokenizer(), &question, &hits);
    let warning = prompt_tokens.and_then(|actual| prompt_warning(actual, expected));
    let all = citations(&hits);
    let used: Vec<Citation> = all
        .into_iter()
        .filter(|c| used_numbers.contains(&c.number))
        .collect();
    let completion_tokens = cairn_core::chat::count_tokens(chunker.tokenizer(), &text) as u64;
    database
        .finish_message(
            message_id,
            &NewMessage {
                role: "assistant",
                text: &text,
                citations: &used,
                citations_validated: validated,
                incomplete,
                reasoning: &reasoning,
                tokens_in: prompt_tokens,
                tokens_out: Some(completion_tokens),
            },
        )
        .map_err(|e| e.to_string())?;
    let _ = app.emit(
        "chat://done",
        ChatDone {
            chat_id,
            message_id,
            text,
            citations: used,
            citations_validated: validated,
            incomplete,
            truncated,
            prompt_tokens,
            completion_tokens: Some(completion_tokens),
            warning,
        },
    );
    Ok(chat_id)
}

#[tauri::command]
async fn chat_stream(
    app: AppHandle,
    project_id: i64,
    chat_id: Option<i64>,
    question: String,
) -> Result<i64, String> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        run_chat(&handle, project_id, chat_id, question, true)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn chat_regenerate(app: AppHandle, chat_id: i64) -> Result<(), String> {
    let database = db(&app)?;
    let chat = database
        .chat(chat_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "chat not found".to_string())?;
    let (user_id, question) = database
        .last_user_message(chat_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "nothing to regenerate".to_string())?;
    database
        .delete_messages_after(chat_id, user_id)
        .map_err(|e| e.to_string())?;
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        run_chat(&handle, chat.project_id, Some(chat_id), question, false).map(|_| ())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
fn list_chats(app: AppHandle, project_id: i64) -> Result<Vec<ChatRow>, String> {
    db(&app)?
        .chats(project_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn chat_messages(app: AppHandle, chat_id: i64) -> Result<Vec<MessageRow>, String> {
    db(&app)?
        .messages(chat_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn chat_rename(app: AppHandle, chat_id: i64, title: String) -> Result<(), String> {
    let title = title.trim();
    if title.is_empty() {
        return Err("title is empty".into());
    }
    db(&app)?
        .rename_chat(chat_id, title)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn chat_delete(app: AppHandle, chat_id: i64) -> Result<(), String> {
    db(&app)?
        .delete_chat(chat_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn settings_get(app: AppHandle) -> Settings {
    let settings = load_settings(&app);
    let path = Settings::path(&config_dir(&app));
    // Create the file on first launch so the autosave target exists and the
    // user can inspect what the app persisted.
    if !path.exists() {
        let _ = settings.save(&path);
    }
    settings
}

#[tauri::command]
fn settings_set(app: AppHandle, mut settings: Settings) -> Result<Settings, String> {
    settings.clamp();
    settings
        .save(&Settings::path(&config_dir(&app)))
        .map_err(|e| e.to_string())?;
    Ok(settings)
}

#[tauri::command]
fn secret_has() -> SecretState {
    secret_state()
}

#[tauri::command]
fn secret_set(key: Option<String>) -> SecretState {
    let key = key
        .map(|k| k.trim().to_string())
        .filter(|k| !k.is_empty());
    let mut stored = false;
    if let Some(entry) = keyring_entry() {
        stored = match &key {
            Some(k) => entry.set_password(k).is_ok(),
            None => entry.delete_credential().is_ok(),
        };
    }
    if stored {
        // Do not leave an older session copy shadowing the keyring one.
        if let Ok(mut slot) = SESSION_KEY.lock() {
            *slot = None;
        }
    } else if let Ok(mut slot) = SESSION_KEY.lock() {
        *slot = key;
    }
    secret_state()
}

#[derive(Debug, Clone, Serialize)]
struct ProviderTest {
    ok: bool,
    latency_ms: u64,
    models: Vec<String>,
    error: Option<String>,
}

#[tauri::command]
async fn provider_test(app: AppHandle) -> Result<ProviderTest, String> {
    let Some(provider) = provider(&app) else {
        return Ok(ProviderTest {
            ok: false,
            latency_ms: 0,
            models: Vec::new(),
            error: Some("set a base URL and a model first".into()),
        });
    };
    tauri::async_runtime::spawn_blocking(move || {
        let started = Instant::now();
        let result = cairn_core::chat::list_models(&provider);
        let latency_ms = started.elapsed().as_millis() as u64;
        match result {
            Ok(models) => ProviderTest {
                ok: true,
                latency_ms,
                models,
                error: None,
            },
            Err(error) => ProviderTest {
                ok: false,
                latency_ms,
                models: Vec::new(),
                error: Some(error.to_string()),
            },
        }
    })
    .await
    .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize)]
struct PromptPreview {
    system: String,
    template: String,
    system_tokens: usize,
    budget_tokens: usize,
    context_tokens: u32,
    max_out: u32,
    top_k: usize,
}

/// Read-only view of the prompt shape and its real token budget. The live
/// meter uses the same numbers after a query; nothing here calls the provider.
#[tauri::command]
fn prompt_preview(app: AppHandle) -> Result<PromptPreview, String> {
    let settings = load_settings(&app);
    let path = cairn_core::embed::tokenizer_cached(model_dir(&app))
        .ok_or_else(|| "embedding model not downloaded yet".to_string())?;
    let chunker = Chunker::from_file(path, settings.advanced.chunk_size).map_err(|e| e.to_string())?;
    let tok = chunker.tokenizer();
    let system = chat_options(&settings).system;
    let context_tokens = settings.effective_context();
    let max_out = settings.effective_max_out();
    Ok(PromptPreview {
        system_tokens: cairn_core::chat::count_tokens(tok, &system),
        budget_tokens: cairn_core::chat::source_budget(tok, context_tokens, max_out, &system),
        template: "Sources:\n[1] path (locator)\n<chunk>\n\nQuestion: <domanda>".into(),
        system,
        context_tokens,
        max_out,
        top_k: settings.effective_top_k(),
    })
}

#[tauri::command]
fn index_reset(app: AppHandle, project_id: i64) -> Result<(), String> {
    db(&app)?
        .clear_project(project_id)
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, Serialize)]
struct DbInfo {
    path: String,
    size_bytes: u64,
    chunks: i64,
    generation: i64,
}

#[tauri::command]
fn db_info(app: AppHandle, project_id: i64) -> Result<DbInfo, String> {
    let database = db(&app)?;
    let path = app_data(&app)?.join("cairn.db");
    Ok(DbInfo {
        size_bytes: fs::metadata(&path).map(|m| m.len()).unwrap_or(0),
        chunks: database.chunk_count(project_id).map_err(|e| e.to_string())?,
        generation: database.generation(project_id).map_err(|e| e.to_string())?,
        path: path.to_string_lossy().into_owned(),
    })
}

#[tauri::command]
fn db_vacuum(app: AppHandle) -> Result<u64, String> {
    let path = app_data(&app)?.join("cairn.db");
    db(&app)?.vacuum(&path).map_err(|e| e.to_string())
}

/// Only metadata reaches the log, but a provider error can echo a header. Drop
/// any line that looks like it carries a credential.
fn redact_log_line(line: &str) -> Option<String> {
    let lower = line.to_lowercase();
    let secret = ["api_key", "api-key", "apikey", "authorization", "bearer ", "sk-"];
    if secret.iter().any(|needle| lower.contains(needle)) {
        None
    } else {
        Some(line.to_string())
    }
}

#[tauri::command]
fn logs_tail(app: AppHandle, limit: usize) -> Result<Vec<String>, String> {
    let dir = app.path().app_log_dir().map_err(|e| e.to_string())?;
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "log"))
        .collect();
    files.sort_by_key(|path| fs::metadata(path).and_then(|m| m.modified()).ok());
    let Some(path) = files.last() else {
        return Ok(Vec::new());
    };
    let text = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let lines: Vec<&str> = text.lines().collect();
    let start = lines.len().saturating_sub(limit.clamp(1, 2000));
    Ok(lines[start..]
        .iter()
        .filter_map(|line| redact_log_line(line))
        .collect())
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

    #[test]
    fn secret_probe_never_panics_or_stalls() {
        let started = Instant::now();
        let state = secret_state();
        assert!(!state.backend.is_empty());
        assert!(started.elapsed() < Duration::from_secs(2), "keyring probe too slow");
    }

    #[test]
    fn debouncer_reports_a_file_change() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("cairn-watch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let mut debouncer = notify_debouncer_full::new_debouncer(
            Duration::from_millis(200),
            None,
            move |result: notify_debouncer_full::DebounceEventResult| {
                if result.is_ok() {
                    let _ = tx.send(());
                }
            },
        )
        .unwrap();
        debouncer
            .watch(&dir, notify_debouncer_full::notify::RecursiveMode::Recursive)
            .unwrap();
        std::thread::sleep(Duration::from_millis(200));
        let mut file = std::fs::File::create(dir.join("a.md")).unwrap();
        file.write_all(b"x").unwrap();
        assert!(rx.recv_timeout(Duration::from_secs(5)).is_ok());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn open_path_stays_inside_the_project() {
        let root = std::env::temp_dir().join(format!("cairn-open-{}", std::process::id()));
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("ok.md"), "x").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc/passwd", root.join("escape.md")).unwrap();
        let db = crate::Db::in_memory().unwrap();
        let project_id = db.ensure_project(&root).unwrap();
        assert!(safe_open_path(&db, project_id, "ok.md").is_ok());
        assert!(safe_open_path(&db, project_id, "../../etc/passwd").is_err());
        #[cfg(unix)]
        assert!(safe_open_path(&db, project_id, "escape.md").is_err());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn index_gate_is_exclusive_and_released_on_drop() {
        let gate = acquire_index_gate(Duration::ZERO).unwrap();
        assert!(acquire_index_gate(Duration::ZERO).is_err());
        drop(gate);
        assert!(acquire_index_gate(Duration::ZERO).is_ok());
    }

    #[test]
    fn log_lines_with_credentials_are_dropped() {
        assert!(redact_log_line("GET /v1/models 200 in 12ms").is_some());
        assert!(redact_log_line("Authorization: Bearer abc").is_none());
        assert!(redact_log_line("api_key=sk-123").is_none());
        assert!(redact_log_line("{\"apiKey\":\"x\"}").is_none());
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
        .plugin(
            tauri_plugin_log::Builder::default()
                .level(tauri_plugin_log::log::LevelFilter::Info)
                // Trace logs from these crates print request bodies and the
                // characters being tokenized: user text must never reach disk.
                .level_for("reqwest", tauri_plugin_log::log::LevelFilter::Warn)
                .level_for("tokenizers", tauri_plugin_log::log::LevelFilter::Warn)
                .level_for("hyper", tauri_plugin_log::log::LevelFilter::Warn)
                .level_for("zbus", tauri_plugin_log::log::LevelFilter::Warn)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            ping,
            pick_project,
            list_projects,
            list_files,
            index_project,
            cancel_index,
            watch_project,
            vision_status,
            vision_consent,
            open_path,
            ask,
            chat_stream,
            chat_regenerate,
            cancel_chat,
            list_chats,
            chat_messages,
            chat_rename,
            chat_delete,
            settings_get,
            settings_set,
            secret_has,
            secret_set,
            provider_test,
            prompt_preview,
            index_reset,
            db_info,
            db_vacuum,
            logs_tail
        ])
        .setup(|app| {
            app.manage(Arc::new(EmbedderHolder::from_app(app.handle())));
            app.manage(Arc::new(VectorCache::new()));
            app.manage(Arc::new(WatcherHolder::default()));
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
                        let index_handle = handle.clone();
                        let _ = index_project(index_handle, project.id).await;
                        // Optional headless question, used to verify the
                        // send path without clicking the window.
                        if let Ok(question) = std::env::var("CAIRN_MEASURE_CHAT") {
                            let id = project.id;
                            let _ = tauri::async_runtime::spawn_blocking(move || {
                                run_chat(&handle, id, None, question, true)
                            })
                            .await;
                        }
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run Cairn");
}
