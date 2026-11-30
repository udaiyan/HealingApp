use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use rusqlite::Connection;

pub struct StudioState {
    pub db: Mutex<Connection>,
    pub unlocked: AtomicBool,
    pub data_dir: PathBuf,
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
