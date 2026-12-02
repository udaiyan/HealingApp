mod commands;
mod state;

use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use tauri::Manager;

use healing_core::db;

use state::StudioState;

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("app data dir: {e}"))?;
            std::fs::create_dir_all(&data_dir)?;
            let db_path = data_dir.join("studio.db");
            let conn = db::open_content(&db_path).map_err(|e| format!("open content db: {e}"))?;
            app.manage(StudioState {
                db: Mutex::new(conn),
                unlocked: AtomicBool::new(false),
                data_dir,
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::unlock,
            commands::list_protocols,
            commands::get_protocol,
            commands::save_draft,
            commands::pick_media,
            commands::approve_protocol,
            commands::retire_protocol,
            commands::try_match,
            commands::publish_pack,
            commands::backup,
            commands::restore,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
