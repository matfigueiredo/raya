use crate::model::AppState;
use anyhow::Result;
use std::path::{Path, PathBuf};

/// The app's own data, kept as one JSON file. Small, readable, easy to move to SQLite later.
pub struct Store {
    file: PathBuf,
}

impl Store {
    pub fn new(dir: &Path) -> Self {
        Self { file: dir.join("state.json") }
    }

    pub fn load(&self) -> AppState {
        std::fs::read_to_string(&self.file)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, state: &AppState) -> Result<()> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let tmp = self.file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(state)?)?;
        std::fs::rename(tmp, &self.file)?;
        Ok(())
    }
}
