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

            // Load AI models
            let mut models_dirs = vec![
                data_dir.join("models"),
                std::path::PathBuf::from("models"),
                std::path::PathBuf::from("../../models"),
                std::path::PathBuf::from("../../../models"),
            ];
            let models_dir = models_dirs
                .drain(..)
                .find(|p| p.exists())
                .unwrap_or_else(|| data_dir.join("models"));

            let embedder_path = models_dir.join("Qwen3-Embedding-0.6B-Q8_0.gguf");
            let chooser_path = models_dir.join("gemma-4-12b-it-qat-q4_0.gguf");

            let embedder = if embedder_path.exists() {
                match healing_ai::llama_impl::LlamaEmbedder::new(&embedder_path) {
                    Ok(m) => Some(Box::new(m) as Box<dyn healing_ai::Embedder + Send + Sync>),
                    Err(e) => {
                        eprintln!("Failed to load embedder: {e}");
                        None
                    }
                }
            } else {
                eprintln!("Embedder model not found at: {}", embedder_path.display());
                None
            };

            let chooser = if chooser_path.exists() {
                match healing_ai::llama_impl::LlamaChooser::new(&chooser_path) {
                    Ok(m) => Some(Box::new(m) as Box<dyn healing_ai::Chooser + Send + Sync>),
                    Err(e) => {
                        eprintln!("Failed to load chooser: {e}");
                        None
                    }
                }
            } else {
                eprintln!("Chooser model not found at: {}", chooser_path.display());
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
