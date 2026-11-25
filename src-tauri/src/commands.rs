use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Instant;

use diffuse_core::chat::{self, AskEvent, ChatConfig};
use diffuse_core::embed::{ensure_model, sha256_file, E5_MODEL_FILE, E5_ONNX_SHA};
use diffuse_core::keyring;
use diffuse_core::model::{Chat, NewMessage, StoredMessage};
use diffuse_core::paths::models_dir;
use diffuse_core::settings::AppConfig;
use tauri::ipc::Channel;
use tauri::State;

use crate::state::AppState;

const KEY_NAME: &str = "provider-key";

type Result<T> = std::result::Result<T, String>;

fn lock<T>(mutex: &std::sync::Mutex<T>) -> Result<std::sync::MutexGuard<'_, T>> {
    mutex.lock().map_err(|_| "internal lock poisoned".to_string())
}

/// `http` is allowed only for loopback: an API key must never cross the LAN in
/// clear text because of a typo in Base URL.
fn validate_base_url(url: &str) -> Result<()> {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .ok_or_else(|| "Base URL must start with http:// or https://".to_string())?;
    let scheme_http = url.starts_with("http://");
    let host_port = rest.split('/').next().unwrap_or_default();
    let host = host_port
        .rsplit_once(':')
        .map(|(host, _)| host)
        .unwrap_or(host_port);
    if scheme_http && !matches!(host, "localhost" | "127.0.0.1" | "[::1]") {
        return Err("http is only allowed for a local provider; use https".into());
    }
    if host.is_empty() {
        return Err("Base URL has no host".into());
    }
    Ok(())
}

fn provider_config(state: &AppState) -> Result<ChatConfig> {
    let config = lock(&state.config)?.clone();
    validate_base_url(&config.provider.base_url)?;
    if config.provider.model.trim().is_empty() {
        return Err("Set a model in Settings → Models first".into());
    }
    let api_key = keyring::get_secret(KEY_NAME).map_err(|e| e.to_string())?;
    Ok(ChatConfig {
        base_url: config.provider.base_url,
        model: config.provider.model,
        api_key,
        temperature: config.provider.temperature,
        top_p: config.provider.top_p,
        max_output: config.retrieval.budget().max_output,
    })
}

#[tauri::command]
pub fn config_get(state: State<'_, Arc<AppState>>) -> Result<AppConfig> {
    Ok(lock(&state.config)?.clone())
}

#[tauri::command]
pub fn config_save(state: State<'_, Arc<AppState>>, config: AppConfig) -> Result<()> {
    validate_base_url(&config.provider.base_url)?;
    config.save(&state.config_path).map_err(|e| e.to_string())?;
    *lock(&state.config)? = config;
    Ok(())
}

#[tauri::command]
pub fn provider_key_status() -> bool {
    keyring::has_secret(KEY_NAME)
}

#[tauri::command]
pub fn provider_key_set(key: String) -> Result<()> {
    if key.trim().is_empty() {
        return Err("The key is empty".into());
    }
    keyring::set_secret(KEY_NAME, key.trim()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn provider_key_clear() -> Result<()> {
    keyring::clear_secret(KEY_NAME).map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
pub struct ProviderModels {
    models: Vec<String>,
    ms: u128,
}

#[tauri::command]
pub fn provider_models(state: State<'_, Arc<AppState>>) -> Result<ProviderModels> {
    let config = lock(&state.config)?.clone();
    validate_base_url(&config.provider.base_url)?;
    let started = Instant::now();
    let models = chat::list_models(&ChatConfig {
        base_url: config.provider.base_url,
        model: config.provider.model,
        api_key: keyring::get_secret(KEY_NAME).map_err(|e| e.to_string())?,
        temperature: config.provider.temperature,
        top_p: config.provider.top_p,
        max_output: config.retrieval.budget().max_output,
    })
    .map_err(|e| e.to_string())?;
    Ok(ProviderModels {
        models,
        ms: started.elapsed().as_millis(),
    })
}

#[derive(serde::Serialize)]
pub struct ModelStatus {
    ready: bool,
    path: String,
    bytes: u64,
    pinned_sha256: String,
}

fn model_path() -> std::path::PathBuf {
    models_dir().join(E5_MODEL_FILE)
}

#[tauri::command]
pub fn model_status() -> ModelStatus {
    let path = model_path();
    let bytes = std::fs::metadata(&path).map(|meta| meta.len()).unwrap_or(0);
    ModelStatus {
        ready: bytes > 0,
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
        Ok(model_status())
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
pub fn chat_set_top_k(
    state: State<'_, Arc<AppState>>,
    chat_id: i64,
    top_k: Option<u32>,
) -> Result<()> {
    let settings = top_k
        .map(|top_k| serde_json::json!({ "topK": top_k.clamp(1, 12) }).to_string());
    lock(&state.db)?
        .set_chat_settings(chat_id, settings.as_deref())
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

fn run_turn(
    state: &AppState,
    chat_id: i64,
    question: &str,
    insert_user: bool,
    channel: &Channel<AskEvent>,
) -> Result<()> {
    let cancel = Arc::new(AtomicBool::new(false));
    lock(&state.cancels)?.insert(chat_id, cancel.clone());
    let result = (|| -> Result<()> {
        let mut db = lock(&state.db)?;
        let chat = db
            .chat(chat_id)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| "chat not found".to_string())?;
        let config = provider_config(state)?;
        if insert_user {
            let title = chat.title.trim();
            if title.is_empty() || title == "New chat" {
                db.rename_chat(chat_id, &auto_title(question))
                    .map_err(|e| e.to_string())?;
            }
            db.add_message(
                chat_id,
                NewMessage {
                    role: "user".into(),
                    content: question.into(),
                    ..Default::default()
                },
            )
            .map_err(|e| e.to_string())?;
        }
        let retrieval = lock(&state.config)?.retrieval.clone();
        let embedder = state.embedder();
        let embedder: Option<&dyn diffuse_core::embed::Embedder> =
            embedder.as_ref().map(|embedder| embedder.as_ref() as &dyn diffuse_core::embed::Embedder);
        let mut emit = |event: AskEvent| {
            let _ = channel.send(event);
        };
        chat::ask(
            &mut db,
            embedder.as_deref(),
            chat_id,
            question,
            &retrieval,
            &config,
            &cancel,
            &mut emit,
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    })();
    lock(&state.cancels)?.remove(&chat_id);
    if let Err(message) = &result {
        let _ = channel.send(AskEvent::Error {
            message: message.clone(),
        });
    }
    result
}

#[tauri::command]
pub async fn chat_send(
    state: State<'_, Arc<AppState>>,
    chat_id: i64,
    question: String,
    on_event: Channel<AskEvent>,
) -> Result<()> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        run_turn(&state, chat_id, question.trim(), true, &on_event)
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
        let question = {
            let mut db = lock(&state.db)?;
            let messages = db.messages(chat_id).map_err(|e| e.to_string())?;
            let question = messages
                .iter()
                .rev()
                .find(|message| message.role == "user")
                .map(|message| message.content.clone())
                .ok_or_else(|| "no question to regenerate".to_string())?;
            db.delete_last_assistant(chat_id).map_err(|e| e.to_string())?;
            question
        };
        run_turn(&state, chat_id, &question, false, &on_event)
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

/// Mirrors a UI log line into the file log. The frontend never sends file
/// contents or credentials here.
#[tauri::command]
pub fn app_log(level: String, category: String, message: String) {
    match level.as_str() {
        "error" => tauri_plugin_log::log::error!(target: "ui", "[{category}] {message}"),
        "warn" => tauri_plugin_log::log::warn!(target: "ui", "[{category}] {message}"),
        _ => tauri_plugin_log::log::info!(target: "ui", "[{category}] {message}"),
    }
}
