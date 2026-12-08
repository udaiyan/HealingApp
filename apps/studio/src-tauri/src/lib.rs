mod commands;
mod state;

use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

use tauri::{Emitter, Manager};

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

            // We no longer block on model loading here
            let state = StudioState {
                db: Mutex::new(conn),
                unlocked: AtomicBool::new(false),
                data_dir: data_dir.clone(),
                embedder: Mutex::new(None),
                chooser: Mutex::new(None),
            };

            app.manage(state);

            let app_handle = app.handle().clone();

            // Spawn background thread for model loading
            std::thread::spawn(move || {
                let state = app_handle.state::<StudioState>();

                // Check data_dir/models first, then fallback to workspace models dir
                let mut models_dirs = vec![
                    state.data_dir.join("models"),
                    std::path::PathBuf::from("models"),
                    std::path::PathBuf::from("../../models"),
                    std::path::PathBuf::from("../../../models"),
                ];
                let models_dir = models_dirs
                    .drain(..)
                    .find(|p| p.exists())
                    .unwrap_or_else(|| state.data_dir.join("models"));

                let embedder_path = models_dir.join("Qwen3-Embedding-0.6B-Q8_0.gguf");
                let chooser_path = models_dir.join("gemma-4-12b-it-qat-q4_0.gguf");

                let mut loaded_any = false;

                if embedder_path.exists() {
                    if let Ok(m) = healing_ai::llama_impl::LlamaEmbedder::new(&embedder_path) {
                        if let Ok(mut guard) = state.embedder.lock() {
                            *guard = Some(Box::new(m));
                            loaded_any = true;
                        }
                    }
                }

                if chooser_path.exists() {
                    if let Ok(m) = healing_ai::llama_impl::LlamaChooser::new(&chooser_path) {
                        if let Ok(mut guard) = state.chooser.lock() {
                            *guard = Some(Box::new(m));
                            loaded_any = true;
                        }
                    }
                }

                let _ = app_handle.emit("models-loaded", loaded_any);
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
            commands::check_models_loaded,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
