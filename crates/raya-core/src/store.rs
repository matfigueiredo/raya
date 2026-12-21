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
        // Bytes, not text: one bad byte must not make the whole list unreadable. A file that
        // is there but cannot be read right now (an antivirus or a backup holding it) is tried
        // again for a moment, since answering "empty" would let the next save write over it.
        let mut bytes = None;
        for attempt in 0..6 {
            match std::fs::read(&self.file) {
                Ok(b) => {
                    bytes = Some(b);
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => return AppState::default(),
                Err(_) if attempt < 5 => std::thread::sleep(std::time::Duration::from_millis(250)),
                Err(_) => {}
            }
        }
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let Some(bytes) = bytes else {
            // Still unreadable: set it aside under another name, so the save that follows does
            // not replace it (a rename often works where reading does not).
            let _ = std::fs::rename(&self.file, self.file.with_extension(format!("json.unreadable-{stamp}")));
            return AppState::default();
        };
        match serde_json::from_str(&String::from_utf8_lossy(&bytes)) {
            Ok(state) => state,
            Err(_) => {
                // Unreadable (cut short by a crash, edited by hand): keep a copy before the
                // next save writes an empty list over it.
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
