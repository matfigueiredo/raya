use serde::{Deserialize, Serialize};

/// Where a project lives: on the Windows disk, or inside a WSL distro.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Location {
    Windows { path: String },
    Wsl { distro: String, path: String },
}

impl Location {
    pub fn path(&self) -> &str {
        match self {
            Location::Windows { path } | Location::Wsl { path, .. } => path,
        }
    }

    pub fn with_path(&self, path: String) -> Location {
        match self {
            Location::Windows { .. } => Location::Windows { path },
            Location::Wsl { distro, .. } => Location::Wsl { distro: distro.clone(), path },
        }
    }

    pub fn label(&self) -> String {
        match self {
            Location::Windows { .. } => "Windows".into(),
            Location::Wsl { distro, .. } => format!("WSL · {distro}"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    pub location: Location,
    /// Branch new tasks start from (the branch checked out when the project was added).
    pub base_branch: String,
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
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppState {
    #[serde(default)]
    pub projects: Vec<Project>,
    #[serde(default)]
    pub tasks: Vec<Task>,
}
