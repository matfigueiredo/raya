use serde::{Deserialize, Serialize};

/// Where a project lives: on the Windows disk, inside a WSL distro, or (in the Linux app)
/// on this machine's own disk.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Location {
    Windows { path: String },
    Wsl { distro: String, path: String },
    /// A folder on the machine Raya runs on, when that machine is Linux (or another Unix).
    Local { path: String },
}

impl Location {
    pub fn path(&self) -> &str {
        match self {
            Location::Windows { path } | Location::Wsl { path, .. } | Location::Local { path } => path,
        }
    }

    pub fn with_path(&self, path: String) -> Location {
        match self {
            Location::Windows { .. } => Location::Windows { path },
            Location::Wsl { distro, .. } => Location::Wsl { distro: distro.clone(), path },
            Location::Local { .. } => Location::Local { path },
        }
    }

    pub fn label(&self) -> String {
        match self {
            Location::Windows { .. } => "Windows".into(),
            Location::Wsl { distro, .. } => format!("WSL · {distro}"),
            Location::Local { .. } => if cfg!(target_os = "macos") { "macOS".into() } else { "Linux".into() },
        }
    }

    /// Runs commands through a POSIX shell (WSL and Linux), not PowerShell.
    pub fn is_unix(&self) -> bool {
        !matches!(self, Location::Windows { .. })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub location: Location,
    /// Branch new tasks start from (the branch checked out when the project was added).
    pub base_branch: String,
    /// False for a plain folder: tasks run in the folder itself, with no worktree, branch or diff.
    #[serde(default = "yes")]
    pub git: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Agent {
    Claude,
    Codex,
    Gemini,
    Opencode,
    Shell,
}

impl Agent {
    /// The command that starts this agent, if it is one.
    pub fn command(self) -> Option<&'static str> {
        match self {
            Agent::Claude => Some("claude"),
            Agent::Codex => Some("codex"),
            Agent::Gemini => Some("gemini"),
            Agent::Opencode => Some("opencode"),
            Agent::Shell => None,
        }
    }

    /// Claude Code reports its state through hooks; the others are read from terminal activity.
    pub fn has_hooks(self) -> bool {
        matches!(self, Agent::Claude)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Task {
    pub id: String,
    pub project_id: String,
    pub title: String,
    /// What the user asked the agent to do; sent as the first message on the first run.
    #[serde(default)]
    pub prompt: String,
    pub branch: String,
    /// The worktree folder, in the project's own world (Windows path or Linux path).
    pub worktree: String,
    pub agent: Agent,
    pub port: u16,
    pub install_deps: bool,
    pub created_at: u64,
    /// Set once the agent has been started at least once, so reopening resumes it.
    #[serde(default)]
    pub started: bool,
    /// Claude Code keeps this task's conversation under the task's own id, so reopening
    /// resumes exactly this conversation. False for tasks made by older versions.
    #[serde(default)]
    pub own_session: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Settings {
    /// "auto" follows the system; or "pt" / "en".
    pub language: String,
    pub ui_font: String,
    pub term_font: String,
    pub term_font_size: u16,
    pub default_agent: Agent,
    pub install_deps: bool,
    pub notifications: bool,
    /// Look for updates on startup and every few hours.
    pub auto_update: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: "auto".into(),
            ui_font: "Inter".into(),
            term_font: "JetBrains Mono".into(),
            term_font_size: 13,
            default_agent: Agent::Claude,
            install_deps: true,
            notifications: true,
            auto_update: true,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppState {
    #[serde(default)]
    pub projects: Vec<Project>,
    #[serde(default)]
    pub tasks: Vec<Task>,
    #[serde(default)]
    pub settings: Settings,
    /// Agent links on the canvas: the `from` task (the lead) can message the `to` task.
    #[serde(default)]
    pub links: Vec<Link>,
    /// The user's brake: while true, no message goes through any link.
    #[serde(default)]
    pub links_paused: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Link {
    pub id: String,
    pub from: String,
    pub to: String,
}
