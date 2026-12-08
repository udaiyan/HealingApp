mod commands;
mod settings;
mod state;

use std::collections::HashMap;
use std::sync::Mutex;

use tauri::{Emitter, Manager};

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

            let embedder_path = settings.embedder_path.clone();
            let chooser_path = settings.chooser_path.clone();

            // Create state with empty models initially
            let state = ClientState {
                data_dir: data_dir.clone(),
                settings: Mutex::new(settings),
                trust: Mutex::new(trust),
                sessions: Mutex::new(HashMap::<uuid::Uuid, ActiveSession>::new()),
                embedder: Mutex::new(None),
                chooser: Mutex::new(None),
            };

            // We need to manage the state BEFORE spawning the thread so the thread can update it.
            // However, since tauri::State is a wrapper, we can't easily pass it to a thread.
            // Instead, we use an Arc<ClientState> if we want, or we just rely on the AppHandle.
            // Tauri's AppHandle allows us to get State from within the thread.
            app.manage(state);

            let app_handle = app.handle().clone();

            // Spawn background thread for model loading
            std::thread::spawn(move || {
                let state = app_handle.state::<ClientState>();

                let mut loaded_any = false;

                if let Some(p) = embedder_path {
                    if std::path::Path::new(&p).exists() {
                        if let Ok(m) =
                            healing_ai::llama_impl::LlamaEmbedder::new(std::path::Path::new(&p))
                        {
                            if let Ok(mut guard) = state.embedder.lock() {
                                *guard = Some(Box::new(m));
                                loaded_any = true;
                            }
                        }
                    }
                }

                if let Some(p) = chooser_path {
                    if std::path::Path::new(&p).exists() {
                        if let Ok(m) =
                            healing_ai::llama_impl::LlamaChooser::new(std::path::Path::new(&p))
                        {
                            if let Ok(mut guard) = state.chooser.lock() {
                                *guard = Some(Box::new(m));
                                loaded_any = true;
                            }
                        }
                    }
                }

                if loaded_any {
                    let _ = app_handle.emit("models-ready", ());
                } else {
                    let _ = app_handle.emit("models-missing", ());
                }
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
            commands::check_models_loaded,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
