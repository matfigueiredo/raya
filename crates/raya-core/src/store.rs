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
        let Ok(text) = std::fs::read_to_string(&self.file) else {
            return AppState::default();
        };
        match serde_json::from_str(&text) {
            Ok(state) => state,
            Err(_) => {
                // Unreadable (cut short by a crash, edited by hand): keep a copy before the
                // next save writes an empty list over it.
                let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                let _ = std::fs::copy(&self.file, self.file.with_extension(format!("json.corrupt-{stamp}")));
                AppState::default()
            }
        }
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
