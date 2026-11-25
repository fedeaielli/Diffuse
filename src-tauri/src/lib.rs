use cairn_core::Embedder;
use tauri::Manager;

#[tauri::command]
fn ping() -> String {
    "cairn".into()
}

/// Forces the embedding runtime to be linked and started inside the Tauri
/// process; without this the shell builds but says nothing about ORT packaging.
#[tauri::command]
fn embedding_model_id(model_dir: String) -> std::result::Result<String, String> {
    let embedder = cairn_core::OnnxEmbedder::load(model_dir).map_err(|e| e.to_string())?;
    Ok(embedder.model_id().to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_log::Builder::default().build())
        .invoke_handler(tauri::generate_handler![ping, embedding_model_id])
        .setup(|app| {
            let window = app.get_webview_window("main").expect("main window");
            window.show()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run Cairn");
}
