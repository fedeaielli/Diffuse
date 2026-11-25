use cairn_core::{
    Chunker, Db, FileView, IndexEvent, IndexStats, OnnxEmbedder, ProjectRow, RetrievalHit,
    RetrievalOptions, MAX_CHUNK_TOKENS,
};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Emitter, Manager};

static CANCEL_INDEX: AtomicBool = AtomicBool::new(false);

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

fn chunker(dir: &Path) -> Result<Chunker, String> {
    let tokenizer = cairn_core::embed::tokenizer_file(dir).map_err(|e| e.to_string())?;
    Chunker::from_file(tokenizer, MAX_CHUNK_TOKENS).map_err(|e| e.to_string())
}

/// A path from the frontend is untrusted. Canonicalise it, then refuse roots
/// and system directories: projects are the only allow-list for file reads.
fn safe_project_root(input: &str) -> Result<PathBuf, String> {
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
    Ok(root)
}

#[tauri::command]
fn add_project(app: AppHandle, path: String) -> Result<ProjectRow, String> {
    let root = safe_project_root(&path)?;
    let db = db(&app)?;
    let id = db.ensure_project(&root).map_err(|e| e.to_string())?;
    db.projects()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| "project not found".into())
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
    let embedder = OnnxEmbedder::load(model_dir(&app)).map_err(|e| e.to_string())?;
    CANCEL_INDEX.store(false, Ordering::Relaxed);

    tauri::async_runtime::spawn_blocking(move || {
        let emitter = app.clone();
        let result = cairn_core::index_project_cancellable(
            &database,
            &root,
            &chunker,
            &embedder,
            |event: IndexEvent| {
                let _ = emitter.emit("index://progress", event);
            },
            || CANCEL_INDEX.load(Ordering::Relaxed),
        );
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
fn ask(app: AppHandle, project_id: i64, question: String) -> Result<AskResult, String> {
    let database = db(&app)?;
    let embedder = OnnxEmbedder::load(model_dir(&app)).map_err(|e| e.to_string())?;
    let options = RetrievalOptions {
        top_k: 6,
        ..Default::default()
    };
    let hits = cairn_core::retrieve(&database, &embedder, project_id, &question, &options)
        .map_err(|e| e.to_string())?;
    let refs = citations(&hits);
    let base_url = std::env::var("CAIRN_BASE_URL").ok();
    let model = std::env::var("CAIRN_MODEL").ok();
    let text = if let (Some(base_url), Some(model)) = (base_url, model) {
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
        let dir = std::env::temp_dir().join("cairn-path-test");
        fs::create_dir_all(&dir).unwrap();
        assert!(safe_project_root(dir.to_str().unwrap()).is_ok());
        fs::remove_dir(dir).unwrap();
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
            add_project,
            list_projects,
            list_files,
            index_project,
            cancel_index,
            ask
        ])
        .setup(|app| {
            let window = app.get_webview_window("main").expect("main window");
            window.show()?;
            if let Ok(path) = std::env::var("CAIRN_MEASURE_PROJECT") {
                let handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    if let Ok(project) = add_project(handle.clone(), path) {
                        let _ = index_project(handle, project.id).await;
                    }
                });
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run Cairn");
}
