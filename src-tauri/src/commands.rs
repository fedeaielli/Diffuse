use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use diffuse_core::chat::{self, AskEvent, ChatConfig};
use diffuse_core::chunk::ChunkOptions;
use diffuse_core::db::Db;
use diffuse_core::index::{index_project, IndexOptions};
use diffuse_core::model::{FileEntry, FileKind, IndexProgress, IndexReport, Project};
use diffuse_core::parse::{self, parse, Parsed};
use diffuse_core::embed::{ensure_model, sha256_file, E5_MODEL_FILE, E5_ONNX_SHA};
use diffuse_core::keyring;
use diffuse_core::model::{Chat, NewMessage, StoredMessage};
use diffuse_core::paths::{checked_file, checked_root, models_dir, resolve_in_root};
use diffuse_core::walk::WalkOptions;
use diffuse_core::settings::AppConfig;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;
use serde_json::{json, Map, Value};

use crate::state::AppState;
use crate::watcher;

const KEY_NAME: &str = "provider-key";
/// A preview is read-only text: past this size the rest is not sent to the
/// webview.
const PREVIEW_LIMIT: usize = 256 * 1024;

type Result<T> = std::result::Result<T, String>;

fn lock<T>(mutex: &std::sync::Mutex<T>) -> Result<std::sync::MutexGuard<'_, T>> {
    mutex.lock().map_err(|_| "internal lock poisoned".to_string())
}

/// A reset must not delete rows while a worker is still past its cancel check.
fn wait_for_workers(state: &AppState) {
    let start = Instant::now();
    loop {
        let busy = state.cancels.lock().map(|map| !map.is_empty()).unwrap_or(false)
            || state.index_cancels.lock().map(|map| !map.is_empty()).unwrap_or(false);
        if !busy || start.elapsed() >= Duration::from_secs(2) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn host_of(url: &str) -> &str {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    let host_port = rest.split('/').next().unwrap_or_default();
    if let Some(rest) = host_port.strip_prefix('[') {
        return rest.split(']').next().unwrap_or(rest);
    }
    host_port
        .rsplit_once(':')
        .map(|(host, _)| host)
        .unwrap_or(host_port)
}

/// RFC1918 only: a private address is where a local inference server lives,
/// not a public host that would leak the key to the internet in clear text.
fn is_private_ipv4(host: &str) -> bool {
    let Ok(address) = host.parse::<std::net::Ipv4Addr>() else {
        return false;
    };
    let [a, b, ..] = address.octets();
    a == 10 || (a == 172 && (16..=31).contains(&b)) || (a == 192 && b == 168)
}

/// `http` is allowed for loopback, or for a private LAN address once the user
/// opts in: an API key must never cross the internet in clear text.
fn validate_base_url(url: &str, allow_private: bool) -> Result<()> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("Base URL must start with http:// or https://".into());
    }
    let host = host_of(url);
    if host.is_empty() {
        return Err("Base URL has no host".into());
    }
    let loopback = matches!(host, "localhost" | "127.0.0.1" | "::1");
    if url.starts_with("http://") && !loopback && !(allow_private && is_private_ipv4(host)) {
        return Err(
            "http is only allowed for a local provider; enable the LAN switch or use https".into(),
        );
    }
    Ok(())
}

fn is_loopback(url: &str) -> bool {
    matches!(host_of(url), "localhost" | "127.0.0.1" | "::1")
}

/// A local endpoint needs no key: loopback, or a private LAN address. A missing
/// keyring must not block a local server just because it has no daemon.
fn is_local(url: &str) -> bool {
    is_loopback(url) || is_private_ipv4(host_of(url))
}

fn provider_settings(state: &AppState) -> Result<ChatConfig> {
    let config = lock(&state.config)?.clone();
    validate_base_url(&config.provider.base_url, config.provider.allow_private_http)?;
    let api_key = match keyring::get_secret(&state.data_dir, KEY_NAME) {
        Ok(secret) => secret,
        // A local endpoint needs no key, so a missing keyring must not block
        // it; a cloud endpoint without one would only 401 later.
        Err(error) if is_local(&config.provider.base_url) => {
            tauri_plugin_log::log::warn!(target: "app", "keyring unavailable: {error}");
            None
        }
        Err(error) => {
            return Err(format!(
                "The OS keyring is unavailable ({error}). Save the key in Settings → Models; it will be stored in a protected file."
            ))
        }
    };
    if api_key.is_none() && !is_local(&config.provider.base_url) {
        return Err("Save an API key in Settings → Models for a remote provider".into());
    }
    Ok(ChatConfig {
        base_url: config.provider.base_url,
        model: config.provider.model,
        api_key,
        temperature: config.provider.temperature,
        top_p: config.provider.top_p,
    })
}

fn model_tuning(config: &AppConfig, model: &str) -> (f32, f32) {
    config
        .model_settings
        .get(model)
        .map(|tune| (tune.temperature, tune.top_p))
        .unwrap_or((config.provider.temperature, config.provider.top_p))
}

#[tauri::command]
pub fn config_get(state: State<'_, Arc<AppState>>) -> Result<AppConfig> {
    Ok(lock(&state.config)?.clone())
}

#[tauri::command]
pub fn config_save(state: State<'_, Arc<AppState>>, mut config: AppConfig) -> Result<()> {
    config.indexing.clamp();
    validate_base_url(&config.provider.base_url, config.provider.allow_private_http)?;
    config.save(&state.config_path).map_err(|e| e.to_string())?;
    let previous = lock(&state.config)?.clone();
    let watcher_changed = previous.indexing.watch != config.indexing.watch
        || previous.indexing.debounce_ms != config.indexing.debounce_ms;
    *lock(&state.config)? = config;
    // Rebuilding every watcher on each settings keystroke would drop events;
    // only the two fields that define them matter here.
    if watcher_changed {
        watcher::apply(state.inner());
    }
    Ok(())
}

#[tauri::command]
pub fn provider_key_status(state: State<'_, Arc<AppState>>) -> bool {
    keyring::has_secret(&state.data_dir, KEY_NAME)
}

#[tauri::command]
pub fn provider_key_set(state: State<'_, Arc<AppState>>, key: String) -> Result<String> {
    if key.trim().is_empty() {
        return Err("The key is empty".into());
    }
    let store = keyring::set_secret(&state.data_dir, KEY_NAME, key.trim())
        .map_err(|e| e.to_string())?;
    if store == keyring::Store::File {
        tauri_plugin_log::log::warn!(
            target: "app",
            "provider key stored in a protected file: OS keyring unavailable"
        );
    }
    Ok(match store {
        keyring::Store::Keyring => "keyring",
        keyring::Store::File => "file",
    }
    .into())
}

#[tauri::command]
pub fn provider_key_clear(state: State<'_, Arc<AppState>>) -> Result<()> {
    keyring::clear_secret(&state.data_dir, KEY_NAME).map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderModels {
    models: Vec<String>,
    ms: u128,
}

#[tauri::command]
pub fn provider_models(state: State<'_, Arc<AppState>>) -> Result<ProviderModels> {
    let started = Instant::now();
    let models = chat::list_models(&provider_settings(&state)?).map_err(|e| e.to_string())?;
    Ok(ProviderModels {
        models,
        ms: started.elapsed().as_millis(),
    })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelStatus {
    ready: bool,
    path: String,
    bytes: u64,
    pinned_sha256: String,
}

fn model_path() -> std::path::PathBuf {
    models_dir().join(E5_MODEL_FILE)
}

fn model_cache_hit(cached: &Option<(u64, i64, String)>, len: u64, mtime: i64) -> Option<String> {
    cached
        .as_ref()
        .filter(|entry| entry.0 == len && entry.1 == mtime)
        .map(|entry| entry.2.clone())
}

#[tauri::command]
pub fn model_status(state: State<'_, Arc<AppState>>) -> ModelStatus {
    model_status_from(&state)
}

fn model_status_from(state: &AppState) -> ModelStatus {
    let path = model_path();
    let meta = std::fs::metadata(&path).ok();
    let bytes = meta.as_ref().map(|meta| meta.len()).unwrap_or(0);
    let mtime = meta
        .as_ref()
        .and_then(|meta| meta.modified().ok())
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|time| time.as_millis() as i64)
        .unwrap_or(0);
    // "Ready" must mean loadable, not "a file with that name exists".
    let hash = state
        .model_hash
        .lock()
        .ok()
        .and_then(|cache| model_cache_hit(&cache, bytes, mtime))
        .or_else(|| {
            let sha = sha256_file(&path).ok()?;
            if let Ok(mut cache) = state.model_hash.lock() {
                *cache = Some((bytes, mtime, sha.clone()));
            }
            Some(sha)
        });
    let ready = bytes > 0 && hash.is_some_and(|sha| sha == E5_ONNX_SHA);
    ModelStatus {
        ready,
        path: path.display().to_string(),
        bytes,
        pinned_sha256: E5_ONNX_SHA.into(),
    }
}

/// Downloads or imports the weights. A wrong hash aborts without leaving the
/// file; the UI shows bytes as they arrive.
#[tauri::command]
pub async fn model_fetch(
    state: State<'_, Arc<AppState>>,
    source: Option<String>,
    progress: Channel<(u64, Option<u64>)>,
) -> Result<ModelStatus> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        ensure_model(&models_dir(), source.as_deref().map(std::path::Path::new), |done, total| {
            let _ = progress.send((done, total));
        })
        .map_err(|e| e.to_string())?;
        // The old session, if any, points at the previous file.
        state.reset_embedder();
        if let Ok(mut cache) = state.model_hash.lock() {
            *cache = None;
        }
        Ok(model_status_from(&state))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn model_verify() -> Result<String> {
    let path = model_path();
    if !path.exists() {
        return Err("The model is not downloaded".into());
    }
    let sha = sha256_file(&path).map_err(|e| e.to_string())?;
    if sha != E5_ONNX_SHA {
        return Err(format!("model hash mismatch: {sha}"));
    }
    Ok(sha)
}

#[tauri::command]
pub fn chats_list(state: State<'_, Arc<AppState>>) -> Result<Vec<Chat>> {
    lock(&state.db)?.chats().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn chat_create(
    state: State<'_, Arc<AppState>>,
    project_id: Option<i64>,
    title: Option<String>,
) -> Result<Chat> {
    let title = title.unwrap_or_else(|| "New chat".into());
    lock(&state.db)?
        .create_chat(project_id, &title)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn chat_rename(state: State<'_, Arc<AppState>>, chat_id: i64, title: String) -> Result<()> {
    let title = title.trim();
    if title.is_empty() {
        return Err("A chat needs a title".into());
    }
    lock(&state.db)?
        .rename_chat(chat_id, title)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn chat_delete(state: State<'_, Arc<AppState>>, chat_id: i64) -> Result<()> {
    lock(&state.db)?
        .delete_chat(chat_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn message_delete(state: State<'_, Arc<AppState>>, message_id: i64) -> Result<()> {
    lock(&state.db)?
        .delete_message(message_id)
        .map_err(|e| e.to_string())
}

/// Chat overrides share one JSON blob: writing one must not erase the other.
fn chat_settings(state: &AppState, chat_id: i64) -> Result<Map<String, Value>> {
    let chat = lock(&state.db)?
        .chat(chat_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "chat not found".to_string())?;
    Ok(match chat.settings_json.as_deref().and_then(|raw| serde_json::from_str(raw).ok()) {
        Some(Value::Object(map)) => map,
        _ => Map::new(),
    })
}

fn put(settings: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    match value {
        Some(value) => { settings.insert(key.to_string(), value); }
        None => { settings.remove(key); }
    }
}

fn save_chat_settings(state: &AppState, chat_id: i64, settings: Map<String, Value>) -> Result<()> {
    let raw = Value::Object(settings).to_string();
    lock(&state.db)?
        .set_chat_settings(chat_id, Some(&raw))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn chat_set_top_k(
    state: State<'_, Arc<AppState>>,
    chat_id: i64,
    top_k: Option<u32>,
) -> Result<()> {
    let mut settings = chat_settings(&state, chat_id)?;
    put(&mut settings, "topK", top_k.map(|top_k| json!(top_k.clamp(1, 12))));
    save_chat_settings(&state, chat_id, settings)
}

#[tauri::command]
pub fn chat_move(
    state: State<'_, Arc<AppState>>,
    chat_id: i64,
    project_id: Option<i64>,
) -> Result<()> {
    lock(&state.db)?
        .set_chat_project(chat_id, project_id)
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn chat_truncate(
    state: State<'_, Arc<AppState>>,
    chat_id: i64,
    message_id: i64,
) -> Result<()> {
    lock(&state.db)?
        .truncate_messages_from(chat_id, message_id)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn chat_messages(state: State<'_, Arc<AppState>>, chat_id: i64) -> Result<Vec<StoredMessage>> {
    lock(&state.db)?
        .messages(chat_id)
        .map_err(|e| e.to_string())
}

fn auto_title(question: &str) -> String {
    let line = question.lines().next().unwrap_or(question).trim();
    line.chars().take(60).collect()
}

/// Read the picked files again at send time, so a changed file is included.
fn attached_text(paths: &[String]) -> Result<String> {
    let mut out = String::new();
    for path in paths {
        let file = checked_file(std::path::Path::new(path)).map_err(|e| e.to_string())?;
        let preview = read_text(&file, FileKind::from_path(&file.to_string_lossy()))?;
        let name = file.file_name().unwrap_or_default().to_string_lossy();
        let extra = format!("\n\nFrom {name}:\n{}", preview.text);
        // shortcut: the whole question caps at PREVIEW_LIMIT, not each file;
        // raise it when a prompt needs more than one full preview.
        if out.len() + extra.len() > PREVIEW_LIMIT {
            break;
        }
        out.push_str(&extra);
    }
    Ok(out)
}

fn run_turn(
    state: &AppState,
    chat_id: i64,
    question: &str,
    attachments: &[String],
    insert_user: bool,
    channel: &Channel<AskEvent>,
) -> Result<()> {
    let stored_question = question;
    let extra = attached_text(attachments)?;
    let question = format!("{question}{extra}");
    let question = question.as_str();
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut cancels = lock(&state.cancels)?;
        if cancels.contains_key(&chat_id) {
            return Err("A reply is already streaming in this chat".to_string());
        }
        cancels.insert(chat_id, cancel.clone());
    }
    let result = (|| -> Result<()> {
        let mut config = provider_settings(state)?;
        let retrieval = lock(&state.config)?.retrieval.clone();
        {
            let mut db = lock(&state.db)?;
            let chat = db
                .chat(chat_id)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "chat not found".to_string())?;
            if config.model.trim().is_empty() {
                return Err("Set a model in Settings → Models first".into());
            }
            let (temperature, top_p) = {
                let cfg = lock(&state.config)?;
                model_tuning(&cfg, &config.model)
            };
            config.temperature = temperature;
            config.top_p = top_p;
            if insert_user {
                let title = chat.title.trim();
                if title.is_empty() || title == "New chat" {
                    db.rename_chat(chat_id, &auto_title(stored_question))
                        .map_err(|e| e.to_string())?;
                }
                db.add_message(
                    chat_id,
                    NewMessage {
                        role: "user".into(),
                        content: stored_question.into(),
                        attachments_json: (!attachments.is_empty()).then(|| json!(attachments).to_string()),
                        ..Default::default()
                    },
                )
                .map_err(|e| e.to_string())?;
            }
        }
        let embedder = state.embedder();
        let embedder: Option<&dyn diffuse_core::embed::Embedder> =
            embedder.as_ref().map(|embedder| embedder.as_ref() as &dyn diffuse_core::embed::Embedder);
        // The provider call does not hold the DB lock: other commands must
        // answer while the answer streams.
        let turn = {
            let db = lock(&state.db)?;
            chat::prepare_turn(
                &db,
                embedder,
                chat_id,
                question,
                &retrieval,
                !insert_user,
                !attachments.is_empty(),
            )
            .map_err(|e| e.to_string())?
        };
        let mut emit = |event: AskEvent| {
            let _ = channel.send(event);
        };
        let answer = chat::stream_turn(&turn, &config, question, &cancel, &mut emit)
            .map_err(|e| e.to_string())?;
        let mut db = lock(&state.db)?;
        // A reset may have deleted the chat while the answer was streaming.
        if db.chat(chat_id).map_err(|e| e.to_string())?.is_none() {
            return Err("chat was removed".into());
        }
        chat::persist_turn(&mut db, &turn, answer, &config.model, &mut emit, !insert_user)
            .map_err(|e| e.to_string())?;
        Ok(())
    })();
    lock(&state.cancels)?.remove(&chat_id);
    if let Err(message) = &result {
        let _ = channel.send(AskEvent::Error {
            // Provider errors may echo the key or a bearer token; never send
            // the raw text to the webview.
            message: redact_log(message),
        });
    }
    result
}

fn empty_question(question: &str, attachments: &[String]) -> bool {
    question.is_empty() && attachments.is_empty()
}

#[tauri::command]
pub async fn chat_send(
    state: State<'_, Arc<AppState>>,
    chat_id: i64,
    question: String,
    attachments: Vec<String>,
    on_event: Channel<AskEvent>,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let question = question.trim();
        if empty_question(question, &attachments) {
            return Err("The question is empty".to_string());
        }
        run_turn(&state, chat_id, question, &attachments, true, &on_event)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn chat_regenerate(
    state: State<'_, Arc<AppState>>,
    chat_id: i64,
    on_event: Channel<AskEvent>,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let (question, attachments) = {
            let db = lock(&state.db)?;
            let messages = db.recent_messages(chat_id, 16).map_err(|e| e.to_string())?;
            let last = messages
                .iter()
                .rev()
                .find(|message| message.role == "user")
                .ok_or_else(|| "no question to regenerate".to_string())?;
            let attachments = last
                .attachments_json
                .as_deref()
                .and_then(|raw| serde_json::from_str::<Vec<String>>(raw).ok())
                .unwrap_or_default();
            (last.content.clone(), attachments)
        };
        run_turn(&state, chat_id, &question, &attachments, false, &on_event)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn chat_stop(state: State<'_, Arc<AppState>>, chat_id: i64) -> Result<()> {
    if let Some(flag) = lock(&state.cancels)?.get(&chat_id) {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[tauri::command]
pub fn projects_list(state: State<'_, Arc<AppState>>) -> Result<Vec<Project>> {
    lock(&state.db)?.projects().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn project_add(state: State<'_, Arc<AppState>>, path: String) -> Result<Project> {
    let root = checked_root(std::path::Path::new(&path)).map_err(|e| e.to_string())?;
    let name = root
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| root.display().to_string());
    let project = lock(&state.db)?
        .add_project(&root, &name)
        .map_err(|e| e.to_string())?;
    watcher::add(state.inner(), &project);
    Ok(project)
}

#[tauri::command]
pub fn project_rename(
    state: State<'_, Arc<AppState>>,
    project_id: i64,
    name: String,
) -> Result<()> {
    let name = name.trim().to_string();
    if name.is_empty() {
        return Err("The project name is empty".into());
    }
    lock(&state.db)?
        .rename_project(project_id, &name)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn project_remove(state: State<'_, Arc<AppState>>, project_id: i64) -> Result<()> {
    watcher::remove(state.inner(), project_id);
    lock(&state.db)?
        .remove_project(project_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn files_list(state: State<'_, Arc<AppState>>, project_id: i64) -> Result<Vec<FileEntry>> {
    lock(&state.db)?.files(project_id).map_err(|e| e.to_string())
}

/// An index run reports through one channel so the UI never polls the DB.
#[derive(serde::Serialize, Clone)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum IndexEvent {
    Progress {
        done: usize,
        total: usize,
        file: String,
    },
    Done {
        report: IndexReport,
    },
    Error {
        message: String,
    },
}

#[tauri::command]
pub async fn index_start(
    state: State<'_, Arc<AppState>>,
    project_id: i64,
    on_event: Channel<IndexEvent>,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let cancel = Arc::new(AtomicBool::new(false));
        {
            // Check and insert under one lock: two runs must not share a project.
            let mut map = lock(&state.index_cancels)?;
            if map.contains_key(&project_id) {
                return Err("An index run for this project is already in progress".to_string());
            }
            map.insert(project_id, cancel.clone());
        }
        let result = (|| -> Result<IndexReport> {
            let embedder = state
                .embedder()
                .ok_or_else(|| "Download the embedding model in Settings → Models first".to_string())?;
            let project = {
                let db = lock(&state.db)?;
                db.project(project_id)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| "project not found".to_string())?
            };
            let indexing = lock(&state.config)?.indexing.clone();
            let options = IndexOptions {
                walk: WalkOptions {
                    max_text_bytes: indexing.max_text_bytes,
                    max_pdf_bytes: indexing.max_pdf_bytes,
                    excludes: indexing.excludes,
                },
                chunks: ChunkOptions {
                    max_tokens: indexing.chunk_tokens as usize,
                    overlap: indexing.overlap_tokens as usize,
                },
            };
            let mut db =
                Db::connect(&state.data_dir.join("diffuse.db")).map_err(|e| e.to_string())?;
            let report = index_project(
                &mut db,
                &project,
                embedder.as_ref(),
                &options,
                &cancel,
                |IndexProgress { done, total, file }| {
                    let _ = on_event.send(IndexEvent::Progress { done, total, file });
                },
            )
            .map_err(|e| e.to_string())?;
            db.touch_project(project_id).map_err(|e| e.to_string())?;
            Ok(report)
        })();
        lock(&state.index_cancels)?.remove(&project_id);
        match result {
            Ok(report) => {
                let _ = on_event.send(IndexEvent::Done { report });
                Ok(())
            }
            Err(message) => {
                if let Ok(mut db) = state.db.lock() {
                    let _ = db.set_project_status(project_id, "error");
                }
                let _ = on_event.send(IndexEvent::Error {
                    message: message.clone(),
                });
                Err(message)
            }
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn index_cancel(state: State<'_, Arc<AppState>>, project_id: i64) -> Result<()> {
    if let Some(flag) = lock(&state.index_cancels)?.get(&project_id) {
        flag.store(true, Ordering::Relaxed);
    }
    Ok(())
}

fn resolved(state: &AppState, project_id: i64, rel_path: &str) -> Result<(std::path::PathBuf, FileKind)> {
    let project = lock(&state.db)?
        .project(project_id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "project not found".to_string())?;
    let path = resolve_in_root(std::path::Path::new(&project.path), rel_path)
        .map_err(|e| e.to_string())?;
    Ok((path, FileKind::from_path(rel_path)))
}

#[derive(serde::Serialize)]
pub struct FilePreview {
    path: String,
    kind: &'static str,
    text: String,
    truncated: bool,
}

/// Extensions lie: a Markdown file named .pdf is still Markdown.
fn has_pdf_magic(path: &std::path::Path) -> bool {
    use std::io::Read;
    let mut file = match std::fs::File::open(path) {
        Ok(file) => file,
        Err(_) => return false,
    };
    let mut head = [0u8; 5];
    file.read_exact(&mut head).is_ok() && &head == b"%PDF-"
}

fn read_text(path: &std::path::Path, declared: FileKind) -> Result<FilePreview> {
    // shortcut: magic-byte sniffing only corrects .pdf; other extensions are
    // trusted. Upgrade with full content sniffing if mislabeled code appears.
    let kind = if declared == FileKind::Pdf && !has_pdf_magic(path) {
        FileKind::Text
    } else {
        declared
    };
    let parsed = if kind == FileKind::Pdf {
        parse::pdf::parse_pdf_limited(&path, Some(PREVIEW_LIMIT))
    } else {
        parse(&path, kind)
    };
    let text = match parsed.map_err(|e| e.to_string())? {
        Parsed::Document(document) => {
            if document.pages.is_empty() {
                document.text
            } else {
                document
                    .pages
                    .iter()
                    .map(|page| format!("— page {} —\n{}", page.number, page.text))
                    .collect::<Vec<_>>()
                    .join("\n\n")
            }
        }
        Parsed::NoText => String::new(),
        Parsed::Unsupported => return Err("This file type has no preview".into()),
    };
    let truncated = text.len() > PREVIEW_LIMIT;
    // ponytail: byte cut, may split a UTF-8 sequence; the UI only displays it.
    let text = if truncated {
        String::from_utf8_lossy(&text.as_bytes()[..PREVIEW_LIMIT]).into_owned()
    } else {
        text
    };
    Ok(FilePreview {
        path: path.display().to_string(),
        kind: kind.as_str(),
        text,
        truncated,
    })
}

#[tauri::command]
pub fn file_preview(
    state: State<'_, Arc<AppState>>,
    project_id: i64,
    rel_path: String,
) -> Result<FilePreview> {
    let (path, kind) = resolved(&state, project_id, &rel_path)?;
    read_text(&path, kind)
}

#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GraphNode {
    rel_path: String,
    kind: String,
}

#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct GraphEdge {
    source: String,
    target: String,
}

#[derive(serde::Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ProjectGraph {
    nodes: Vec<GraphNode>,
    edges: Vec<GraphEdge>,
}

/// Resolved wiki links between indexed files, for the project graph view.
#[tauri::command]
pub fn project_graph(
    state: State<'_, Arc<AppState>>,
    project_id: i64,
) -> Result<ProjectGraph> {
    let db = lock(&state.db)?;
    let nodes = db
        .files(project_id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|file| GraphNode { rel_path: file.rel_path, kind: file.kind })
        .collect();
    let edges = db
        .link_edges(project_id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|(source, target)| GraphEdge { source, target })
        .collect();
    Ok(ProjectGraph { nodes, edges })
}

/// A native dialog returns a path the user chose; it still gets canonicalized
/// and kept out of system directories, but it need not belong to a project.
/// A picked file is read whole, so cap it before touching its bytes.
fn checked_attachment(path: &str, max_bytes: u64) -> Result<(std::path::PathBuf, FileKind)> {
    let picked = checked_file(std::path::Path::new(path)).map_err(|e| e.to_string())?;
    let bytes = std::fs::metadata(&picked).map_err(|e| e.to_string())?.len();
    if bytes > max_bytes {
        return Err(format!("Files over {} MB cannot be attached", max_bytes / (1024 * 1024)));
    }
    let kind = FileKind::from_path(&picked.to_string_lossy());
    Ok((picked, kind))
}

#[tauri::command]
pub fn file_attach(state: State<'_, Arc<AppState>>, path: String) -> Result<FilePreview> {
    // shortcut: picked files are read but never indexed or cited; add a
    // temporary attachment store when they should become sources. The bytes
    // that reach the prompt are still cut at PREVIEW_LIMIT by read_text.
    let indexing = lock(&state.config)?.indexing.clone();
    let max = if FileKind::from_path(&path) == FileKind::Pdf {
        indexing.max_pdf_bytes
    } else {
        indexing.max_text_bytes
    };
    let (picked, kind) = checked_attachment(&path, max)?;
    read_text(&picked, kind)
}

#[tauri::command]
pub fn file_attach_project(
    state: State<'_, Arc<AppState>>,
    project_id: i64,
    rel_path: String,
) -> Result<FilePreview> {
    let (path, kind) = resolved(&state, project_id, &rel_path)?;
    read_text(&path, kind)
}

#[tauri::command]
pub fn file_open(
    app: AppHandle,
    state: State<'_, Arc<AppState>>,
    project_id: i64,
    rel_path: String,
) -> Result<()> {
    let (path, _) = resolved(&state, project_id, &rel_path)?;
    app.opener()
        .open_path(path.display().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

fn external_url_ok(url: &str) -> bool {
    url.starts_with("http://") || url.starts_with("https://")
}

#[tauri::command]
pub fn open_url(app: AppHandle, url: String) -> Result<()> {
    if !external_url_ok(&url) {
        return Err("Only http(s) links can be opened".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DataStats {
    data_dir: String,
    models_dir: String,
    db_bytes: u64,
    model_bytes: u64,
}

#[tauri::command]
pub fn data_stats(state: State<'_, Arc<AppState>>) -> DataStats {
    let model_path = model_path();
    DataStats {
        data_dir: state.data_dir.display().to_string(),
        models_dir: models_dir().display().to_string(),
        // The WAL file counts too, or a busy DB looks tiny.
        db_bytes: ["diffuse.db", "diffuse.db-wal"]
            .iter()
            .filter_map(|name| std::fs::metadata(state.data_dir.join(name)).ok())
            .map(|meta| meta.len())
            .sum(),
        model_bytes: std::fs::metadata(&model_path).map(|meta| meta.len()).unwrap_or(0),
    }
}

#[tauri::command]
pub fn settings_export(state: State<'_, Arc<AppState>>, path: String) -> Result<()> {
    // shortcut: path comes from the UI save dialog and is only checked for its
    // extension; move the dialog into Rust if a second caller ever appears.
    if !path.to_ascii_lowercase().ends_with(".json") {
        return Err("Settings must be exported to a .json file".into());
    }
    let config = lock(&state.config)?.clone();
    config
        .save(std::path::Path::new(&path))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn data_reset(state: State<'_, Arc<AppState>>, remove_model: bool) -> Result<()> {
    // Stop running work before deleting the rows it writes to.
    if let Ok(map) = state.cancels.lock() {
        for flag in map.values() {
            flag.store(true, Ordering::Relaxed);
        }
    }
    if let Ok(map) = state.index_cancels.lock() {
        for flag in map.values() {
            flag.store(true, Ordering::Relaxed);
        }
    }
    if let Ok(mut watchers) = state.watchers.lock() {
        watchers.clear();
    }
    wait_for_workers(state.inner());
    lock(&state.db)?.reset_data().map_err(|e| e.to_string())?;
    if remove_model {
        state.reset_embedder();
        if let Ok(mut cache) = state.model_hash.lock() {
            *cache = None;
        }
        let _ = std::fs::remove_file(model_path());
        let _ = std::fs::remove_file(models_dir().join(format!("{E5_MODEL_FILE}.part")));
    }
    Ok(())
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LogFile {
    name: String,
    bytes: u64,
    modified: u64,
}

fn log_dir(app: &AppHandle) -> Result<std::path::PathBuf> {
    app.path().app_log_dir().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn logs_list(app: AppHandle) -> Result<Vec<LogFile>> {
    let dir = log_dir(&app)?;
    let mut files: Vec<LogFile> = std::fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .filter_map(|entry| entry.ok())
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            if !meta.is_file() {
                return None;
            }
            Some(LogFile {
                name: entry.file_name().to_string_lossy().to_string(),
                bytes: meta.len(),
                modified: meta
                    .modified()
                    .ok()
                    .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
                    .map(|since| since.as_secs())
                    .unwrap_or(0),
            })
        })
        .collect();
    files.sort_by(|a, b| b.modified.cmp(&a.modified));
    Ok(files)
}

/// Reads the tail of one log file. The name is checked against the log
/// directory, so the UI cannot ask for an arbitrary path.
#[tauri::command]
pub fn logs_read(app: AppHandle, name: String, lines: usize) -> Result<String> {
    if name.contains('/') || name.contains('\\') || name.starts_with('.') {
        return Err("invalid log name".into());
    }
    let path = log_dir(&app)?.join(&name);
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let limit = lines.clamp(1, 2000);
    let mut tail: Vec<&str> = text.lines().rev().take(limit).collect();
    tail.reverse();
    // Defence in depth: nothing should log a key, but a pasted curl command
    // or a provider error could echo one.
    Ok(tail
        .iter()
        .map(|line| redact_log(line))
        .collect::<Vec<_>>()
        .join("\n"))
}

fn sensitive_key(key: &str) -> bool {
    matches!(
        key.trim_matches(|c: char| !c.is_alphanumeric() && c != '_')
            .to_ascii_lowercase()
            .as_str(),
        "api_key" | "apikey" | "key" | "token" | "secret" | "password"
    )
}

fn redact_word(word: &str) -> (String, bool) {
    if word.starts_with("sk-") {
        return ("[redacted]".into(), false);
    }
    for sep in ['=', ':'] {
        if let Some((key, value)) = word.split_once(sep) {
            if sensitive_key(key) {
                if value.is_empty() {
                    return (word.to_string(), true);
                }
                return (format!("{key}{sep}[redacted]"), false);
            }
        }
    }
    (word.to_string(), false)
}

fn redact_log(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut redact_next = false;
    for word in line.split_whitespace() {
        if redact_next {
            out.push_str("[redacted]");
            redact_next = false;
        } else {
            let (shown, next_is_value) = redact_word(word);
            out.push_str(&shown);
            redact_next = next_is_value || word.eq_ignore_ascii_case("bearer");
        }
        out.push(' ');
    }
    out.trim_end().to_string()
}

/// Mirrors a UI log line into the file log. The frontend never sends file
/// contents or credentials here.
#[tauri::command]
pub fn app_log(level: String, category: String, message: String) {
    let message = redact_log(&message);
    match level.as_str() {
        "error" => tauri_plugin_log::log::error!(target: "ui", "[{category}] {message}"),
        "warn" => tauri_plugin_log::log::warn!(target: "ui", "[{category}] {message}"),
        _ => tauri_plugin_log::log::info!(target: "ui", "[{category}] {message}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn graph_nodes_use_camel_case_fields() {
        let node = GraphNode {
            rel_path: "notes/a.md".into(),
            kind: "markdown".into(),
        };
        let json = serde_json::to_value(node).unwrap();
        assert_eq!(json["relPath"], "notes/a.md");
    }

    #[test]
    fn per_model_tuning_falls_back_to_the_provider() {
        let mut config = AppConfig::default();
        config.provider.temperature = 0.4;
        config.provider.top_p = 0.7;
        assert_eq!(model_tuning(&config, "unknown"), (0.4, 0.7));
        config.model_settings.insert(
            "m1".into(),
            diffuse_core::settings::ModelSettings {
                temperature: 0.9,
                top_p: 0.6,
            },
        );
        assert_eq!(model_tuning(&config, "m1"), (0.9, 0.6));
        assert_eq!(model_tuning(&config, "m2"), (0.4, 0.7));
    }

    #[test]
    fn only_http_links_reach_the_os_opener() {
        assert!(external_url_ok("https://example.com/a"));
        assert!(external_url_ok("http://localhost:1234"));
        assert!(!external_url_ok("file:///etc/passwd"));
        assert!(!external_url_ok("mailto:someone@example.com"));
    }

    #[test]
    fn private_http_requires_the_switch() {
        assert!(validate_base_url("http://127.0.0.1:11434/v1", false).is_ok());
        assert!(validate_base_url("http://localhost:8080/v1", false).is_ok());
        assert!(validate_base_url("http://[::1]:11434/v1", false).is_ok());
        assert!(validate_base_url("https://api.example.com/v1", false).is_ok());
        assert!(validate_base_url("http://192.168.1.13:8889/v1", false).is_err());
        assert!(validate_base_url("http://192.168.1.13:8889/v1", true).is_ok());
        assert!(validate_base_url("http://10.0.0.5:8889/v1", true).is_ok());
        assert!(validate_base_url("http://172.16.4.2:8889/v1", true).is_ok());
        assert!(validate_base_url("http://172.32.4.2:8889/v1", true).is_err());
        assert!(validate_base_url("http://8.8.8.8:8889/v1", true).is_err());
        assert!(validate_base_url("http://evil.example.com:8889/v1", true).is_err());
    }

    #[test]
    fn local_endpoints_may_skip_the_keyring() {
        assert!(is_local("http://127.0.0.1:11434/v1"));
        assert!(is_local("http://localhost:8080/v1"));
        assert!(is_local("https://[::1]:443/v1"));
        assert!(is_local("http://[::1]/v1"));
        assert_eq!(host_of("http://[::1]:8080/v1"), "::1");
        assert!(is_local("http://192.168.1.10:8000/v1"));
        assert!(is_local("http://10.0.0.5:8889/v1"));
        assert!(is_local("http://172.16.4.2:8889/v1"));
        assert!(!is_local("https://api.example.com/v1"));
        assert!(!is_local("http://172.32.4.2:8889/v1"));
        assert!(!is_local("http://8.8.8.8:8889/v1"));
    }

    #[test]
    fn redacts_keys_and_bearer_tokens() {
        assert_eq!(
            redact_log("provider failed with sk-live-123 at /v1/chat"),
            "provider failed with [redacted] at /v1/chat"
        );
        assert_eq!(
            redact_log("Authorization: Bearer abc.def.ghi"),
            "Authorization: Bearer [redacted]"
        );
        assert_eq!(
            redact_log("request api_key=abc123 token=s3cr3t secret=x"),
            "request api_key=[redacted] token=[redacted] secret=[redacted]"
        );
        assert_eq!(redact_log("indexed 12 files"), "indexed 12 files");
    }

    #[test]
    fn auto_title_uses_the_first_question_line() {
        assert_eq!(auto_title("Where is deployment documented?\nmore"), "Where is deployment documented?");
        assert_eq!(auto_title("  spaced title  "), "spaced title");
    }

    #[test]
    fn pdf_magic_distinguishes_a_real_pdf_from_markdown() {
        let path = std::env::temp_dir().join(format!("diffuse-magic-{}.pdf", std::process::id()));
        std::fs::write(&path, "# Not a PDF\n").unwrap();
        assert!(!has_pdf_magic(&path));
        std::fs::write(&path, b"%PDF-1.4\n").unwrap();
        assert!(has_pdf_magic(&path));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn stream_errors_are_redacted_before_the_webview() {
        let error = "provider failed with sk-live-123 at /v1/chat".to_string();
        assert_eq!(redact_log(&error), "provider failed with [redacted] at /v1/chat");
    }

    #[test]
    fn model_hash_cache_only_hits_the_same_file_version() {
        let cached = Some((100, 12, "abc".into()));
        assert_eq!(model_cache_hit(&cached, 100, 12).as_deref(), Some("abc"));
        assert!(model_cache_hit(&cached, 101, 12).is_none());
        assert!(model_cache_hit(&cached, 100, 13).is_none());
        assert!(model_cache_hit(&None, 100, 12).is_none());
    }

    #[test]
    fn an_attachment_counts_as_a_question() {
        assert!(empty_question("", &[]));
        assert!(!empty_question("", &["note.md".into()]));
        assert!(!empty_question("why?", &[]));
    }

    #[test]
    fn json_shaped_keys_are_redacted() {
        let line = "provider 401: api_key: abc123, token: xyz";
        let out = redact_log(line);
        assert!(!out.contains("abc123"));
        assert!(!out.contains("xyz"));
        assert!(!redact_log("provider 401: ?key=abc123").contains("abc123"));
    }

    #[test]
    fn oversized_attachments_are_refused_before_reading() {
        let dir = std::env::temp_dir();
        let path = dir.join(format!("diffuse-attach-{}.txt", std::process::id()));
        std::fs::write(&path, "ok").unwrap();
        assert!(checked_attachment(path.to_str().unwrap(), 1024).is_ok());
        let big = dir.join(format!("diffuse-attach-big-{}.txt", std::process::id()));
        std::fs::write(&big, vec![b'x'; 2048]).unwrap();
        assert!(checked_attachment(big.to_str().unwrap(), 1024).is_err());
        assert!(checked_attachment(big.to_str().unwrap(), 4096).is_ok());
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_file(&big).unwrap();
    }

    #[test]
    fn attached_text_caps_the_whole_question() {
        let dir = std::env::temp_dir();
        let mut paths = Vec::new();
        for index in 0..3 {
            let path = dir.join(format!("diffuse-cap-{index}-{}.txt", std::process::id()));
            std::fs::write(&path, vec![b'x'; 100_000]).unwrap();
            paths.push(path.to_string_lossy().to_string());
        }
        let joined = attached_text(&paths).unwrap();
        assert!(joined.len() <= PREVIEW_LIMIT, "{} bytes", joined.len());
        for path in &paths {
            let _ = std::fs::remove_file(path);
        }
    }

    #[test]
    fn chat_overrides_do_not_erase_each_other() {
        let mut settings = Map::new();
        put(&mut settings, "topK", Some(json!(4)));
        put(&mut settings, "model", Some(json!("m1")));
        assert_eq!(settings["topK"], json!(4));
        put(&mut settings, "model", None);
        assert_eq!(settings["topK"], json!(4));
        assert!(settings.get("model").is_none());
    }
}
