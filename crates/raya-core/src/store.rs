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
        match serde_json::from_str::<AppState>(&String::from_utf8_lossy(&bytes)) {
            Ok(mut state) => {
                // Up to 0.7.8 a task without a prompt was saved with this Portuguese name.
                for t in state.tasks.iter_mut().filter(|t| t.title == "Nova tarefa") {
                    t.title.clear();
                }
                state
            }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_portuguese_default_name_is_dropped() {
        let dir = std::env::temp_dir().join(format!("raya-store-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let task = |title: &str| {
            serde_json::json!({ "id": title, "project_id": "p", "title": title, "branch": "", "worktree": "", "agent": "claude", "port": 0, "install_deps": false, "created_at": 0 })
        };
        let state = serde_json::json!({ "projects": [], "tasks": [task("Nova tarefa"), task("Nova tarefa 2")] });
        std::fs::write(dir.join("state.json"), state.to_string()).unwrap();
        let titles: Vec<String> = Store::new(&dir).load().tasks.into_iter().map(|t| t.title).collect();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(titles, ["", "Nova tarefa 2"]);
    }

    /// Settings saved before the spoken language existed keep what they had, and get "auto".
    #[test]
    fn older_settings_speak_auto() {
        let dir = std::env::temp_dir().join(format!("raya-store-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("state.json"), serde_json::json!({ "settings": { "language": "pt" } }).to_string()).unwrap();
        let settings = Store::new(&dir).load().settings;
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!((settings.language.as_str(), settings.voice_language.as_str()), ("pt", "auto"));
    }
}
