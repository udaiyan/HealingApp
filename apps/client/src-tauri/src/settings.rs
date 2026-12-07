use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub region_id: String,
    pub terms_accepted: bool,
    pub active_healer_id: Option<String>,
    pub embedder_path: Option<String>,
    pub chooser_path: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            region_id: "uk".into(),
            terms_accepted: false,
            active_healer_id: None,
            embedder_path: None,
            chooser_path: None,
        }
    }
}

impl Settings {
    pub fn load(data_dir: &Path) -> Self {
        let path = data_dir.join("settings.json");
        std::fs::read_to_string(&path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, data_dir: &Path) -> std::io::Result<()> {
        let path = data_dir.join("settings.json");
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let bytes = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        std::fs::write(path, bytes)
    }
}
