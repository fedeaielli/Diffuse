use tauri_plugin_log::log;

/// Mirrors a UI log line into the file log. The frontend never sends file
/// contents or credentials here.
#[tauri::command]
pub fn app_log(level: String, category: String, message: String) {
    match level.as_str() {
        "error" => log::error!(target: "ui", "[{category}] {message}"),
        "warn" => log::warn!(target: "ui", "[{category}] {message}"),
        _ => log::info!(target: "ui", "[{category}] {message}"),
    }
}
