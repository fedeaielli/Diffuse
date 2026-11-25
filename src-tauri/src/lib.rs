use tauri::Manager;

#[tauri::command]
fn ping() -> String {
    "cairn".into()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_log::Builder::default().build())
        .invoke_handler(tauri::generate_handler![ping])
        .setup(|app| {
            let window = app.get_webview_window("main").expect("main window");
            window.show()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("failed to run Cairn");
}
