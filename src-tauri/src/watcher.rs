use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use diffuse_core::chunk::ChunkOptions;
use diffuse_core::db::Db;
use diffuse_core::index::{index_project, IndexOptions};
use diffuse_core::model::Project;
use diffuse_core::walk::WalkOptions;
use notify_debouncer_full::notify::RecursiveMode;
use tauri::Emitter;
use notify_debouncer_full::{
    new_debouncer, notify, DebounceEventResult, Debouncer, RecommendedCache,
};

use crate::state::AppState;

pub type Handle = Debouncer<notify::RecommendedWatcher, RecommendedCache>;

/// Watches one project root. Any debounced change reruns the normal
/// incremental index: unchanged files are skipped by size and mtime, so no
/// separate event bookkeeping is needed.
pub fn spawn(state: &Arc<AppState>, project: &Project, debounce: Duration) -> Result<Handle, String> {
    let state = state.clone();
    let project_id = project.id;
    let root = PathBuf::from(&project.path);
    let mut debouncer = new_debouncer(debounce, None, move |result: DebounceEventResult| {
        match result {
            Ok(events) if !events.is_empty() => reindex(&state, project_id),
            Ok(_) => {}
            Err(errors) => {
                tauri_plugin_log::log::warn!(target: "app", "watcher: {errors:?}");
            }
        }
    })
    .map_err(|e| e.to_string())?;
    debouncer
        .watch(&root, RecursiveMode::Recursive)
        .map_err(|e| e.to_string())?;
    Ok(debouncer)
}

fn reindex(state: &AppState, project_id: i64) {
    let Some(embedder) = state.embedder() else {
        return;
    };
    let cancel = Arc::new(AtomicBool::new(false));
    {
        // A manual run already owns the project; its larger scan covers this
        // edit. Check and insert under one lock so neither run is lost.
        let Ok(mut map) = state.index_cancels.lock() else {
            return;
        };
        if map.contains_key(&project_id) {
            return;
        }
        map.insert(project_id, cancel.clone());
    }
    // A watcher run must not touch the shared index status: that state belongs
    // to manual runs only. Once the tree is refreshed, tell the UI to reload it.
    let result = (|| -> Result<(), String> {
        let config = state.config.lock().map_err(|_| "config lock poisoned")?.clone();
        let project = {
            let db = state.db.lock().map_err(|_| "db lock poisoned")?;
            db.project(project_id)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| "project removed".to_string())?
        };
        let previous_status = project.status.clone();
        let options = IndexOptions {
            walk: WalkOptions {
                max_text_bytes: config.indexing.max_text_bytes,
                max_pdf_bytes: config.indexing.max_pdf_bytes,
                excludes: config.indexing.excludes,
            },
            chunks: ChunkOptions {
                max_tokens: config.indexing.chunk_tokens as usize,
                overlap: config.indexing.overlap_tokens as usize,
            },
        };
        let mut db =
            Db::connect(&state.data_dir.join("diffuse.db")).map_err(|e| e.to_string())?;
        let outcome = index_project(&mut db, &project, embedder.as_ref(), &options, &cancel, |_| {})
            .map_err(|e| e.to_string());
        // index_project writes status for manual runs; a watcher run only
        // refreshes files, so put back whatever the UI was showing.
        {
            let mut shared = state.db.lock().map_err(|_| "db lock poisoned")?;
            let _ = shared.set_project_status(project_id, &previous_status);
        }
        outcome?;
        let _ = state.app.emit(
            "index-files-changed",
            serde_json::json!({ "projectId": project_id }),
        );
        Ok(())
    })();
    if let Ok(mut map) = state.index_cancels.lock() {
        map.remove(&project_id);
    }
    if let Err(error) = result {
        tauri_plugin_log::log::error!(target: "app", "watcher reindex: {error}");
    }
}

/// Rebuilds the watcher set from the current settings. Dropping a debouncer
/// stops its thread, so disabling the watcher needs no per-handle bookkeeping.
pub fn apply(state: &Arc<AppState>) {
    let (watch, debounce) = match state.config.lock() {
        Ok(config) => (
            config.indexing.watch,
            Duration::from_millis(config.indexing.debounce_ms.clamp(100, 5000)),
        ),
        Err(_) => return,
    };
    let Ok(mut watchers) = state.watchers.lock() else {
        return;
    };
    watchers.clear();
    if !watch {
        return;
    }
    let projects = match state.db.lock() {
        Ok(db) => db.projects().unwrap_or_default(),
        Err(_) => return,
    };
    for project in projects {
        match spawn(state, &project, debounce) {
            Ok(handle) => {
                watchers.insert(project.id, handle);
            }
            Err(error) => {
                tauri_plugin_log::log::warn!(
                    target: "app",
                    "watcher for {}: {error}",
                    project.path
                );
            }
        }
    }
}

pub fn add(state: &Arc<AppState>, project: &Project) {
    let (watch, debounce) = match state.config.lock() {
        Ok(config) => (
            config.indexing.watch,
            Duration::from_millis(config.indexing.debounce_ms.clamp(100, 5000)),
        ),
        Err(_) => return,
    };
    if !watch {
        return;
    }
    match spawn(state, project, debounce) {
        Ok(handle) => {
            if let Ok(mut watchers) = state.watchers.lock() {
                watchers.insert(project.id, handle);
            }
        }
        Err(error) => {
            tauri_plugin_log::log::warn!(target: "app", "watcher for {}: {error}", project.path);
        }
    }
}

pub fn remove(state: &AppState, project_id: i64) {
    if let Ok(mut watchers) = state.watchers.lock() {
        watchers.remove(&project_id);
    }
}
