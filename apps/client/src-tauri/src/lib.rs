mod commands;
mod settings;
mod state;

use std::collections::HashMap;
use std::sync::Mutex;

use tauri::Manager;

use settings::Settings;
use state::{ActiveSession, ClientState};

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let data_dir = app
                .path()
                .app_data_dir()
                .map_err(|e| format!("app data dir: {e}"))?;
            std::fs::create_dir_all(&data_dir)?;
            let settings = Settings::load(&data_dir);
            let trust = healing_core::pack::TrustStore::load(&data_dir.join("trust.json"))
                .map_err(|e| format!("load trust: {e}"))?;

            let embedder = if let Some(p) = &settings.embedder_path {
                if std::path::Path::new(p).exists() {
                    healing_ai::llama_impl::LlamaEmbedder::new(std::path::Path::new(p))
                        .map(|m| Box::new(m) as Box<dyn healing_ai::Embedder + Send + Sync>)
                        .ok()
                } else {
                    None
                }
            } else {
                None
            };

            let chooser = if let Some(p) = &settings.chooser_path {
                if std::path::Path::new(p).exists() {
                    healing_ai::llama_impl::LlamaChooser::new(std::path::Path::new(p))
                        .map(|m| Box::new(m) as Box<dyn healing_ai::Chooser + Send + Sync>)
                        .ok()
                } else {
                    None
                }
            } else {
                None
            };

            app.manage(ClientState {
                data_dir,
                settings: Mutex::new(settings),
                trust: Mutex::new(trust),
                sessions: Mutex::new(HashMap::<uuid::Uuid, ActiveSession>::new()),
                embedder: Mutex::new(embedder),
                chooser: Mutex::new(chooser),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::accept_terms,
            commands::set_region,
            commands::set_model_paths,
            commands::pick_model_file,
            commands::import_pack_dialog,
            commands::import_pack_path,
            commands::list_healers,
            commands::set_active_healer,
            commands::get_active_healer,
            commands::start_session,
            commands::send_message,
            commands::confirm_match,
            commands::answer_screening,
            commands::get_step,
            commands::report_worse,
            commands::complete_session,
            commands::list_history,
            commands::export_history,
            commands::delete_history,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
