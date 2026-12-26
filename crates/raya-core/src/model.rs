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
    /// The project's board: columns the task cards move through.
    #[serde(default)]
    pub board: Board,
    /// A folder without git of its own that groups repositories one level down (front, back…):
    /// each of them, with the branch its tasks start from. Empty for every other project.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repos: Vec<SubRepo>,
}

/// A repository directly inside a project folder that groups several.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct SubRepo {
    /// Its folder's name inside the project folder.
    pub dir: String,
    /// The branch checked out there when it was found: new tasks start from it.
    pub base_branch: String,
}

impl Project {
    /// A folder that groups repositories (no git of its own).
    pub fn is_multi(&self) -> bool {
        !self.git && !self.repos.is_empty()
    }

    pub fn repo(&self, dir: &str) -> Option<&SubRepo> {
        self.repos.iter().find(|r| r.dir == dir)
    }
}

/// What moves cards into a column by itself. None: only the user puts cards there.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ColumnRule {
    /// Ideas: cards that have not started (no agent, branch or worktree yet).
    Note,
    /// The agent is working.
    Working,
    /// The agent is waiting for you (a question or a permission).
    Waiting,
    /// The agent finished its turn: ready for review.
    Done,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Column {
    pub id: String,
    /// Empty for the built-in columns until the user renames them (the interface shows a
    /// translated name for their ids).
    #[serde(default)]
    pub name: String,
    pub color: String,
    #[serde(default)]
    pub rule: Option<ColumnRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Board {
    pub columns: Vec<Column>,
}

/// The ids of the built-in columns, in their default order.
pub const DEFAULT_COLUMN_IDS: [&str; 5] = ["backlog", "progress", "waiting", "review", "done"];

impl Default for Board {
    fn default() -> Self {
        let col = |id: &str, color: &str, rule: Option<ColumnRule>| Column { id: id.into(), name: String::new(), color: color.into(), rule };
        Board {
            columns: vec![
                col("backlog", "#9aa3b2", Some(ColumnRule::Note)),
                col("progress", "#9ec0f5", Some(ColumnRule::Working)),
                col("waiting", "#f2b661", Some(ColumnRule::Waiting)),
                col("review", "#7dd3a8", Some(ColumnRule::Done)),
                col("done", "#6b7380", None),
            ],
        }
    }
}

impl Board {
    pub fn with_rule(&self, rule: ColumnRule) -> Option<&Column> {
        self.columns.iter().find(|c| c.rule == Some(rule))
    }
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
    Copilot,
    /// Google's Antigravity CLI (`agy`), which took Gemini CLI's place for most accounts.
    Antigravity,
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
            Agent::Copilot => Some("copilot"),
            Agent::Antigravity => Some("agy"),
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
    /// Some: an idea in the backlog that has not started yet (no branch, no worktree, no
    /// port). It keeps the branch choice made when it was written down.
    #[serde(default)]
    pub draft: Option<Draft>,
    /// The board column the card is in (a column id of its project). Empty: not placed yet.
    #[serde(default)]
    pub column: String,
    /// When the card entered that column (seconds since 1970, like `created_at`).
    #[serde(default)]
    pub column_since: u64,
    /// The user moved the card by hand: a finished turn does not move it again (a new
    /// "working" or "waiting" does).
    #[serde(default)]
    pub pinned: bool,
    /// The pull request of the task's branch, last time it was looked up.
    #[serde(default)]
    pub pr: Option<PrInfo>,
    /// Works right in the project folder, on the branch checked out there: no worktree, no
    /// branch of its own. Deleting the task never touches the folder.
    #[serde(default)]
    pub in_project: bool,
    /// Waits for another task to reach the project's base branch: then a backlog card starts by
    /// itself, and an agent already working is told once to bring the base in.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub after: Option<After>,
    /// In a project that groups repositories, a task with a copy of its own: the repositories
    /// it has a worktree of (each in a folder of that name inside `worktree`), with the branch
    /// each one started from. Kept with the task, so it does not depend on the project's list
    /// staying the same. Empty for every other task.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub repos: Vec<SubRepo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct After {
    /// The task waited for.
    pub task: String,
    /// The base branch's commit when the wait began: that task's work already in it then
    /// does not count as arriving.
    #[serde(default)]
    pub base: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Draft {
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub existing_branch: bool,
    #[serde(default)]
    pub install_deps: bool,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PrState {
    Draft,
    Open,
    Merged,
    Closed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PrInfo {
    pub number: u32,
    pub state: PrState,
    pub url: String,
    /// When this was looked up (seconds since 1970).
    #[serde(default)]
    pub checked_at: u64,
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
    /// Keep small status hooks in the user's Antigravity, Gemini CLI, OpenCode and GitHub Copilot setup, so their cards
    /// move by themselves in Raias. Off: Raya takes them out and does not put them back.
    pub agent_hooks: bool,
    /// Show how much of the Claude plan's session and weekly limits is used, in the status bar.
    pub claude_usage: bool,
    /// The language spoken to the agents ("pt", "en", "es"), or "auto" for Whisper to work it out.
    pub voice_language: String,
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
            agent_hooks: true,
            claude_usage: true,
            voice_language: "auto".into(),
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
    /// Agent links: the `from` task (the lead) can message the `to` task.
    #[serde(default)]
    pub links: Vec<Link>,
    /// The user's brake: while true, no message goes through any link.
    #[serde(default)]
    pub links_paused: bool,
    #[serde(default)]
    pub plans: Vec<crate::plan::Plan>,
    /// The plan skills' texts the user rewrote.
    #[serde(default)]
    pub methods: crate::plan::Methods,
    /// Questions to ask again in a project's next plans.
    #[serde(default)]
    pub kept: Vec<crate::plan::Kept>,
    /// What was agreed in the plans, kept true after the merge.
    #[serde(default)]
    pub deals: Vec<crate::deals::Deal>,
    /// The test commands the user let Raya run, by project.
    #[serde(default)]
    pub allowed: Vec<crate::deals::Allowed>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Link {
    pub id: String,
    pub from: String,
    pub to: String,
}
