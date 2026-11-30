use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use diffuse_core::db::Db;
use diffuse_core::embed::FastEmbedder;
use diffuse_core::paths::models_dir;
use diffuse_core::settings::AppConfig;
use tauri::AppHandle;

/// Process-wide state. The SQLite connection and the ONNX session are not
/// `Sync`, so each lives behind a mutex; a single UI never contends for them
/// except when two chats stream at once.
pub struct AppState {
    /// Watcher runs report through here: they have no frontend channel.
    pub app: AppHandle,
    pub db: Mutex<Db>,
    pub config: Mutex<AppConfig>,
    pub config_path: PathBuf,
    pub data_dir: PathBuf,
    embedder: Mutex<Option<Arc<FastEmbedder>>>,
    /// (size, mtime in ms, SHA-256) so model_status does not rehash 118 MB.
    pub model_hash: Mutex<Option<(u64, i64, String)>>,
    /// One flag per streaming chat, so Stop reaches the worker thread.
    pub cancels: Mutex<HashMap<i64, Arc<AtomicBool>>>,
    /// Same, keyed by project id, kept apart from the chat flags.
    pub index_cancels: Mutex<HashMap<i64, Arc<AtomicBool>>>,
    /// One debounced watcher per project; dropping it stops the thread.
    pub watchers: Mutex<HashMap<i64, crate::watcher::Handle>>,
}

impl AppState {
    pub fn new(app: AppHandle, data_dir: &Path) -> Result<Self, String> {
        std::fs::create_dir_all(data_dir).map_err(|e| e.to_string())?;
        let db = Db::open(&data_dir.join("diffuse.db")).map_err(|e| e.to_string())?;
        let config_path = data_dir.join("settings.json");
        let config = AppConfig::load(&config_path).map_err(|e| e.to_string())?;
        Ok(Self {
            app,
            db: Mutex::new(db),
            config: Mutex::new(config),
            config_path,
            data_dir: data_dir.to_path_buf(),
            embedder: Mutex::new(None),
            model_hash: Mutex::new(None),
            cancels: Mutex::new(HashMap::new()),
            index_cancels: Mutex::new(HashMap::new()),
            watchers: Mutex::new(HashMap::new()),
        })
    }

    /// Drops the cached session after a model download or import.
    pub fn reset_embedder(&self) {
        if let Ok(mut slot) = self.embedder.lock() {
            *slot = None;
        }
    }

    /// Loads the ONNX session on first use. A missing or broken model is not
    /// fatal: retrieval degrades to FTS and the UI says so.
    pub fn embedder(&self) -> Option<Arc<FastEmbedder>> {
        let mut slot = self.embedder.lock().ok()?;
        if let Some(embedder) = slot.as_ref() {
            return Some(embedder.clone());
        }
        if !models_dir().join(diffuse_core::embed::E5_MODEL_FILE).exists() {
            return None;
        }
        match FastEmbedder::load(&models_dir(), 4) {
            Ok(embedder) => {
                let embedder = Arc::new(embedder);
                *slot = Some(embedder.clone());
                Some(embedder)
            }
            Err(error) => {
                tauri_plugin_log::log::error!(target: "app", "model load failed: {error}");
                None
            }
        }
    }
}
