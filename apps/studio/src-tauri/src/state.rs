use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use rusqlite::Connection;

use healing_ai::{Chooser, Embedder};

pub struct StudioState {
    pub db: Mutex<Connection>,
    pub unlocked: AtomicBool,
    pub data_dir: PathBuf,
    pub embedder: Mutex<Option<Box<dyn Send + Sync + Embedder>>>,
    #[allow(dead_code)]
    pub chooser: Mutex<Option<Box<dyn Send + Sync + Chooser>>>,
}

impl StudioState {
    pub fn require_unlocked(&self) -> Result<(), String> {
        if self.unlocked.load(Ordering::SeqCst) {
            Ok(())
        } else {
            Err("Studio is locked. Unlock first.".into())
        }
    }
}
