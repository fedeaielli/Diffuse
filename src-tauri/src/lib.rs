mod commands;
mod state;
mod watcher;

use std::sync::Arc;

use tauri::Manager;
use tauri_plugin_log::log;

use state::AppState;

pub fn run() {
    tauri::Builder::default()
        // A second launch raises the window instead of opening another one.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            use tauri::Manager;
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_log::Builder::new()
                .targets([
                    tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::LogDir {
                        file_name: Some("diffuse".into()),
                    }),
                    tauri_plugin_log::Target::new(tauri_plugin_log::TargetKind::Stdout),
                ])
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(5))
                .max_file_size(5 * 1024 * 1024)
                .level(tauri_plugin_log::log::LevelFilter::Info)
                .build(),
        )
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            let state = Arc::new(AppState::new(app.handle().clone(), &data_dir)?);
            // Existing projects are watched before the window opens.
            watcher::apply(&state);
            app.manage(state);
            log::info!(target: "app", "diffuse {} starting", env!("CARGO_PKG_VERSION"));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::app_log,
            commands::config_get,
            commands::config_save,
            commands::provider_key_status,
            commands::provider_key_set,
            commands::provider_key_clear,
            commands::provider_models,
            commands::model_status,
            commands::model_fetch,
            commands::model_verify,
            commands::chats_list,
            commands::chat_create,
            commands::chat_rename,
            commands::chat_delete,
            commands::message_delete,
            commands::chat_truncate,
            commands::chat_messages,
            commands::chat_set_top_k,
            commands::chat_move,
            commands::chat_send,
            commands::chat_regenerate,
            commands::chat_stop,
            commands::projects_list,
            commands::project_add,
            commands::project_rename,
            commands::project_remove,
            commands::files_list,
            commands::file_attach_project,
            commands::index_start,
            commands::index_cancel,
            commands::file_preview,
            commands::project_graph,
            commands::file_attach,
            commands::file_open,
            commands::open_url,
            commands::data_stats,
            commands::settings_export,
            commands::data_reset,
            commands::logs_list,
            commands::logs_read,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Diffuse");
}
