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

            app.manage(StudioState {
                db: Mutex::new(conn),
                unlocked: AtomicBool::new(false),
                data_dir,
                embedder: Mutex::new(embedder),
                chooser: Mutex::new(chooser),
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
