//! Creating and removing tasks, and working out how to start their terminals.

use crate::exec::{self, host_path, local_home, user_home_windows, which_windows, wsl_home, wsl_unc};
use crate::git;
use crate::model::{Agent, AppState, Draft, Location, Project, Task};
use anyhow::{anyhow, Result};
use serde::Deserialize;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// What a terminal should run. Mirrors `raya_pty::SpawnSpec` without the size.
#[derive(Debug, Clone)]
pub struct Launch {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: Option<String>,
    pub env: Vec<(String, String)>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct NewTask {
    pub project_id: String,
    /// What the agent should do. The first line (shortened) becomes the task title.
    pub prompt: String,
    pub agent: Agent,
    #[serde(default)]
    pub branch: Option<String>,
    /// True: `branch` already exists and the task works on it. False: a new branch is made.
    #[serde(default)]
    pub existing_branch: bool,
    #[serde(default)]
    pub install_deps: bool,
    /// True: only write the idea down (backlog card). No branch, worktree or port until it starts.
    #[serde(default)]
    pub draft: bool,
    /// True: work right in the project folder, on its current branch (no worktree, no new branch).
    #[serde(default)]
    pub in_project: bool,
    /// A backlog card that starts by itself once this task reaches the base branch.
    #[serde(default)]
    pub after: Option<String>,
}

pub fn slugify(s: &str) -> String {
    let mut out = String::new();
    for c in s.to_lowercase().chars() {
        let c = match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' | 'å' => 'a',
            'é' | 'ê' | 'è' | 'ë' => 'e',
            'í' | 'î' | 'ì' | 'ï' => 'i',
            'ó' | 'ô' | 'õ' | 'ö' | 'ò' => 'o',
            'ú' | 'ü' | 'ù' | 'û' => 'u',
            'ç' => 'c',
            'ñ' => 'n',
            'ý' | 'ÿ' => 'y',
            c => c,
        };
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').to_string();
    let mut words = String::new();
    for w in out.split('-') {
        if words.len() + w.len() + 1 > 40 {
            break;
        }
        if !words.is_empty() {
            words.push('-');
        }
        words.push_str(w);
    }
    if words.is_empty() { "tarefa".into() } else { words }
}

/// Short names for a task's folder and branch: at most four words, without the little ones
/// ("trocar-texto-botao-finalizar", not "trocar-o-texto-do-botao-de-finalizar-compra").
pub fn task_slug(s: &str) -> String {
    const SMALL: &[&str] = &[
        "a", "o", "as", "os", "um", "uma", "de", "do", "da", "dos", "das", "e", "em", "no", "na", "nos", "nas", "para", "pra",
        "por", "com", "que", "the", "an", "of", "to", "in", "on", "for", "and", "with", "at", "by", "is",
    ];
    let full = slugify(s);
    let mut words: Vec<&str> = full.split('-').filter(|w| !SMALL.contains(w)).collect();
    if words.is_empty() {
        words = full.split('-').collect();
    }
    let mut out = String::new();
    for w in words.into_iter().take(4) {
        if !out.is_empty() && out.len() + w.len() + 1 > 32 {
            break;
        }
        if !out.is_empty() {
            out.push('-');
        }
        out.push_str(w);
    }
    if out.is_empty() { "tarefa".into() } else { out }
}

/// The last part of a path, Windows or Linux style.
pub fn folder_name(path: &str) -> &str {
    path.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("")
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

pub fn allocate_port(state: &AppState) -> u16 {
    (3100..4000).find(|p| !state.tasks.iter().any(|t| t.port == *p)).unwrap_or(3999)
}

/// Raya's own folder on the project's side: `~/.raya` in WSL and on Linux, `%USERPROFILE%\.raya`
/// on Windows. Returns (path as seen inside that world, same path as the app can open it).
pub(crate) fn raya_dir(loc: &Location) -> Result<(String, String)> {
    match loc {
        Location::Windows { .. } => {
            let p = format!(r"{}\.raya", user_home_windows());
            Ok((p.clone(), p))
        }
        Location::Local { .. } => {
            let p = format!("{}/.raya", local_home());
            Ok((p.clone(), p))
        }
        Location::Wsl { distro, .. } => {
            let inside = format!("{}/.raya", wsl_home(distro)?);
            let unc = wsl_unc(distro, &inside);
            Ok((inside, unc))
        }
    }
}

/// Where an image pasted into a terminal is saved, on the project's side: `~/.raya/paste/`.
/// Answers the path as the terminal's programs see it and the path the app writes to (inside
/// WSL they differ). Pasted images older than a day are cleared on the way. `keep`: it is context
/// of a plan, which agents may read later; it goes in `~/.raya/context/` and stays 90 days.
pub fn paste_file(loc: &Location, ext: &str, keep: bool) -> Result<(String, String)> {
    let (inside, host) = raya_dir(loc)?;
    let (folder, days) = if keep { ("context", 90) } else { ("paste", 1) };
    let dir = host_path(&host, folder);
    std::fs::create_dir_all(&dir)?;
    let limit = std::time::Duration::from_secs(days * 24 * 3600);
    for old in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if old.metadata().and_then(|m| m.modified()).is_ok_and(|at| at.elapsed().is_ok_and(|age| age > limit)) {
            let _ = std::fs::remove_file(old.path());
        }
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let name = format!("image-{stamp}.{ext}");
    Ok((join(loc, &join(loc, &inside, folder), &name), host_path(&dir, &name)))
}

/// The user's home on the project's side, as the app can open it.
pub(crate) fn user_settings_home(loc: &Location) -> Result<String> {
    Ok(match loc {
        Location::Windows { .. } => user_home_windows(),
        Location::Local { .. } => local_home(),
        Location::Wsl { distro, .. } => exec::wsl_unc(distro, &wsl_home(distro)?),
    })
}

pub(crate) fn join(loc: &Location, a: &str, b: &str) -> String {
    match loc {
        Location::Windows { .. } => format!(r"{a}\{b}"),
        Location::Wsl { .. } | Location::Local { .. } => format!("{a}/{b}"),
    }
}

/// The file the agent's hooks write the task status into, as the app can read it.
pub fn status_file(loc: &Location, task_id: &str) -> Result<String> {
    let (_, host) = raya_dir(loc)?;
    Ok(host_path(&host, &format!("status/{task_id}")))
}

/// Makes the status folder, clears an old status, and returns the file's path as the agent
/// sees it (inside WSL: a Linux path).
fn prepare_status_file(loc: &Location, task_id: &str) -> Result<String> {
    let (inside, host) = raya_dir(loc)?;
    // Windows and WSL folders are only there when Raya runs on Windows.
    if cfg!(windows) || matches!(loc, Location::Local { .. }) {
        std::fs::create_dir_all(host_path(&host, "status"))?;
        let _ = std::fs::remove_file(host_path(&host, &format!("status/{task_id}")));
        let _ = std::fs::remove_file(host_path(&host, &format!("status/{task_id}{ENDED}")));
    }
    Ok(join(loc, &join(loc, &inside, "status"), task_id))
}

/// Next to the status file: there once the agent has exited and only the shell is left in its
/// terminal. Anything typed there now would run as a command.
const ENDED: &str = ".ended";

pub fn agent_ended(loc: &Location, task_id: &str) -> bool {
    status_file(loc, task_id).is_ok_and(|f| Path::new(&format!("{f}{ENDED}")).exists())
}

/// The app can open this path to look at a file in the task's folder.
pub fn host_view(loc: &Location, path: &str) -> String {
    match loc {
        Location::Windows { .. } | Location::Local { .. } => path.to_string(),
        Location::Wsl { distro, .. } => wsl_unc(distro, path),
    }
}

static ENGLISH: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The app's language, for the name of a task made without a prompt or a branch: "raya/task"
/// or "raya/tarefa".
pub fn set_english(on: bool) {
    ENGLISH.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// Empty when there is no prompt: the window then shows "New task" in its own language.
pub fn title_from_prompt(prompt: &str) -> String {
    let first = prompt.trim().lines().next().unwrap_or("").trim();
    let mut title: String = first.chars().take(60).collect();
    if first.chars().count() > 60 {
        title = title.trim_end().to_string() + "…";
    }
    title
}

fn branch_name(b: &str) -> String {
    b.trim().strip_prefix("raya/").unwrap_or(b.trim()).to_string()
}

/// Writes an idea down as a backlog card: nothing on disk, no git, no port.
pub fn create_draft(project: &Project, input: &NewTask) -> Task {
    let branch = input.branch.clone().map(|b| b.trim().to_string()).filter(|b| !b.is_empty());
    let title = if input.prompt.trim().is_empty() {
        branch.as_deref().map(branch_name).unwrap_or_default()
    } else {
        title_from_prompt(&input.prompt)
    };
    let at = now();
    Task {
        id: uuid::Uuid::new_v4().to_string(),
        project_id: project.id.clone(),
        title,
        prompt: input.prompt.trim().to_string(),
        branch: String::new(),
        worktree: String::new(),
        agent: input.agent,
        port: 0,
        install_deps: input.install_deps,
        created_at: at,
        started: false,
        own_session: true,
        draft: Some(Draft { branch, existing_branch: input.existing_branch, install_deps: input.install_deps }),
        column: crate::board::note_column(&project.board),
        column_since: at,
        pinned: false,
        pr: None,
        in_project: false,
        after: None,
        repos: vec![],
    }
}

/// Starts a backlog card: its worktree, branch and port are made now. The card keeps its id,
/// title, description, agent and creation time.
pub fn start_draft(state: &AppState, project: &Project, draft: &Task, input: &NewTask) -> Result<Task> {
    if draft.draft.is_none() {
        return Err(anyhow!("essa tarefa já começou"));
    }
    let made = create_task_named(state, project, input, Some(&draft.title))?;
    Ok(Task {
        id: draft.id.clone(),
        title: draft.title.clone(),
        prompt: draft.prompt.clone(),
        agent: draft.agent,
        created_at: draft.created_at,
        draft: None,
        pinned: false,
        column_since: now(),
        // Started by hand before the task it waits for arrived: its agent is told when it does.
        after: draft.after.clone(),
        ..made
    })
}

pub fn create_task(state: &AppState, project: &Project, input: &NewTask) -> Result<Task> {
    create_task_named(state, project, input, None)
}

/// `keep_title`: a card that already has a name (a backlog idea being started).
fn create_task_named(state: &AppState, project: &Project, input: &NewTask, keep_title: Option<&str>) -> Result<Task> {
    let custom_branch = input.branch.clone().filter(|b| !b.trim().is_empty());
    // No opening message: the agent just opens, and the task is named after its branch.
    let no_prompt = input.prompt.trim().is_empty();
    let mut title = keep_title.map(String::from).unwrap_or_else(|| title_from_prompt(&input.prompt));
    // The task's folder is named after its branch (or its title, or "tarefa").
    let slug = match custom_branch.as_deref() {
        Some(b) => task_slug(&branch_name(b)),
        None if title.trim().is_empty() => if ENGLISH.load(std::sync::atomic::Ordering::Relaxed) { "task" } else { "tarefa" }.into(),
        None => task_slug(&title.replace('…', "")),
    };
    let column = crate::board::start_column(&project.board);
    let at = now();
    // Two projects whose folders have the same name must not share a folder for their tasks.
    let same_name = state.projects.iter().any(|p| p.id != project.id && slugify(&p.name) == slugify(&project.name));
    let project_slug = if same_name {
        format!("{}-{}", slugify(&project.name), &project.id[..project.id.len().min(6)])
    } else {
        slugify(&project.name)
    };

    // A folder that groups repositories, each task in a copy of its own: one worktree per repository.
    if project.is_multi() && !input.in_project {
        return create_multi_task(state, project, input, title, slug, &project_slug, column, at, no_prompt && keep_title.is_none());
    }

    // A task that works in the project folder itself needs it there (on WSL a terminal opened
    // "in" a missing folder would quietly start in the home folder instead).
    if (!project.git || input.in_project) && exec::folder_gone(&project.location) {
        return Err(anyhow!("a pasta do projeto não existe mais ({})", project.location.path()));
    }

    // A plain folder (or a folder that groups repositories, worked in right there): the task
    // works in the folder itself.
    if !project.git {
        return Ok(Task {
            id: uuid::Uuid::new_v4().to_string(),
            project_id: project.id.clone(),
            title,
            prompt: input.prompt.trim().to_string(),
            branch: String::new(),
            worktree: project.location.path().to_string(),
            agent: input.agent,
            port: allocate_port(state),
            install_deps: input.install_deps,
            created_at: at,
            started: false,
            own_session: true,
            draft: None,
            column,
            column_since: at,
            pinned: false,
            pr: None,
            in_project: true,
            after: None,
            repos: vec![],
        });
    }

    // Right in the project folder, on whatever branch is checked out there.
    if input.in_project {
        let branch = git::current_branch(&project.location)?;
        if no_prompt && keep_title.is_none() {
            title = branch.clone();
        }
        return Ok(Task {
            id: uuid::Uuid::new_v4().to_string(),
            project_id: project.id.clone(),
            title,
            prompt: input.prompt.trim().to_string(),
            branch,
            worktree: project.location.path().to_string(),
            agent: input.agent,
            port: allocate_port(state),
            install_deps: false,
            created_at: at,
            started: false,
            own_session: true,
            draft: None,
            column,
            column_since: at,
            pinned: false,
            pr: None,
            in_project: true,
            after: None,
            repos: vec![],
        });
    }

    // The worktree is `<raya>/<project>/<task>/<project folder name>`: the terminal prompt,
    // the agents and the editor show the project's own name, and the branch tells the tasks
    // apart.
    let base = tasks_root(&project.location, &project_slug)?;
    let inner = inner_name(project, &project_slug);
    // The same title again (or a branch left behind by a deleted task) gets -2, -3...
    // instead of an error. A branch the user typed is used as it is.
    let mut found = None;
    for n in 1..=50 {
        let name = if n == 1 { slug.clone() } else { format!("{slug}-{n}") };
        let task_dir = join(&project.location, &base, &name);
        let worktree = join(&project.location, &task_dir, &inner);
        let branch = custom_branch.clone().unwrap_or_else(|| format!("raya/{name}"));
        let folder_taken = state.tasks.iter().any(|t| t.worktree == worktree || t.worktree == task_dir)
            || exec::folder_exists(&project.location.with_path(task_dir.clone()));
        let branch_taken = custom_branch.is_none() && git::branch_exists(&project.location, &branch);
        if !folder_taken && !branch_taken {
            found = Some((worktree, branch));
            break;
        }
    }
    let (worktree, branch) = found.ok_or_else(|| anyhow!("já existem tarefas demais com esse nome neste projeto"))?;
    if no_prompt && keep_title.is_none() {
        title = branch_name(&branch);
    }
    if custom_branch.is_some() {
        let exists = git::branch_exists(&project.location, &branch);
        if input.existing_branch && !exists {
            return Err(anyhow!("a branch {branch} não existe neste projeto"));
        }
        if !input.existing_branch && exists {
            return Err(anyhow!(
                "já existe uma branch chamada {branch}. Escolha outro nome, ou use a opção de trabalhar numa branch que já existe"
            ));
        }
    }

    // Make sure the parent folder exists, then let git create the worktree.
    let view = host_view(&project.location, &worktree);
    if let Some(parent) = Path::new(&view).parent() {
        std::fs::create_dir_all(parent)?;
    }
    let made = if input.existing_branch && custom_branch.is_some() {
        git::worktree_checkout(&project.location, &branch, &worktree)
    } else {
        git::worktree_add(&project.location, &branch, &worktree, &project.base_branch)
    };
    if let Err(e) = made {
        // The task's folder made above stays empty: without this, the next try would find
        // the name taken and become "-2".
        if let Some(parent) = Path::new(&view).parent() {
            let _ = std::fs::remove_dir(parent);
        }
        return Err(e);
    }
    copy_env_files(&project.location, &worktree);

    Ok(Task {
        id: uuid::Uuid::new_v4().to_string(),
        project_id: project.id.clone(),
        title,
        prompt: input.prompt.trim().to_string(),
        branch,
        worktree,
        agent: input.agent,
        port: allocate_port(state),
        install_deps: input.install_deps,
        created_at: at,
        started: false,
        own_session: true,
        draft: None,
        column,
        column_since: at,
        pinned: false,
        pr: None,
        in_project: false,
        after: None,
        repos: vec![],
    })
}

/// Where Raya keeps a project's task folders: `<home>/raya/<project>`. A project that lives
/// right there (`~/raya`, say: Raya's own code) gets `<home>/raya-tasks/<project>` instead, so
/// its tasks' copies never land inside its own working tree.
fn tasks_root(loc: &Location, project_slug: &str) -> Result<String> {
    let (home, sep) = match loc {
        Location::Windows { .. } => (user_home_windows(), '\\'),
        Location::Wsl { distro, .. } => (wsl_home(distro)?, '/'),
        Location::Local { .. } => (local_home(), '/'),
    };
    let root = |folder: &str| format!("{home}{sep}{folder}{sep}{project_slug}");
    let plain = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_lowercase();
    let project = plain(loc.path());
    let inside = |r: &str| plain(r) == project || plain(r).starts_with(&format!("{project}/"));
    Ok(TASK_FOLDERS.iter().map(|f| root(f)).find(|r| !inside(r)).unwrap_or_else(|| root(TASK_FOLDERS[0])))
}

/// The folders in the user's home that hold task folders (see `tasks_root`).
const TASK_FOLDERS: [&str; 2] = ["raya", "raya-tasks"];

/// The name of a project folder, as a task's own copy of it is named.
fn inner_name(project: &Project, project_slug: &str) -> String {
    match folder_name(project.location.path()) {
        n if n.is_empty() || n.contains(':') => project_slug.to_string(),
        n => n.to_string(),
    }
}

/// One repository of a task in a project that groups several.
pub struct TaskRepo {
    /// Its folder inside the project folder (and inside the task's copy).
    pub dir: String,
    /// The checkout the task works in.
    pub wt: Location,
    /// The project's own checkout of it.
    pub main: Location,
    /// The branch the task started from, and merges back into.
    pub base: String,
}

/// The project's own checkout of one of the repositories its folder groups.
pub fn repo_location(project: &Project, dir: &str) -> Location {
    project.location.with_path(join(&project.location, project.location.path(), dir))
}

/// A task with a copy of its own of several repositories (whatever the project looks like now).
fn has_own_repos(task: &Task) -> bool {
    task.draft.is_none() && !task.in_project && !task.repos.is_empty()
}

/// A task that works on the repositories of a folder that groups several: in a copy of its
/// own, or right in the project folder.
pub fn multi_task(project: &Project, task: &Task) -> bool {
    has_own_repos(task) || (task.draft.is_none() && task.in_project && project.is_multi())
}

/// The repositories a task works on. A task in a copy of its own: the ones it has a worktree
/// of, with the bases they started from. A task right in a folder that groups repositories:
/// the project's, as they are now. Empty for every other task.
pub fn task_repos(project: &Project, task: &Task) -> Vec<TaskRepo> {
    let loc = &project.location;
    if has_own_repos(task) {
        task.repos
            .iter()
            .map(|r| TaskRepo {
                dir: r.dir.clone(),
                wt: loc.with_path(join(loc, &task.worktree, &r.dir)),
                main: repo_location(project, &r.dir),
                base: r.base_branch.clone(),
            })
            .collect()
    } else if multi_task(project, task) {
        project
            .repos
            .iter()
            .map(|r| TaskRepo { dir: r.dir.clone(), wt: repo_location(project, &r.dir), main: repo_location(project, &r.dir), base: r.base_branch.clone() })
            .collect()
    } else {
        vec![]
    }
}

/// A task with a copy of its own of every repository in the project folder: the folder
/// `<raya>/<project>/<task>/<project folder name>` gets a worktree of each one, all on the same
/// branch, plus the loose files at the project's top (CLAUDE.md, docker-compose.yml, .env…).
/// Nothing is left behind when one of the worktrees cannot be made.
#[allow(clippy::too_many_arguments)]
fn create_multi_task(
    state: &AppState,
    project: &Project,
    input: &NewTask,
    mut title: String,
    slug: String,
    project_slug: &str,
    column: String,
    at: u64,
    name_after_branch: bool,
) -> Result<Task> {
    let loc = &project.location;
    let custom_branch = input.branch.clone().filter(|b| !b.trim().is_empty()).map(|b| b.trim().to_string());
    let root = tasks_root(loc, project_slug)?;
    let inner = inner_name(project, project_slug);
    let mains: Vec<(String, Location)> = project.repos.iter().map(|r| (r.dir.clone(), loc.with_path(join(loc, loc.path(), &r.dir)))).collect();
    if let Some(b) = &custom_branch {
        if let Some((dir, _)) = mains.iter().find(|(_, m)| git::branch_exists(m, b)) {
            return Err(anyhow!("já existe uma branch chamada {b} em {dir}. Escolha outro nome"));
        }
    }
    std::fs::create_dir_all(host_view(loc, &root))?;
    // The task's folder is claimed by creating it: two tasks started at the same moment with
    // the same name never share one, and undoing a failed start only touches what it made.
    let mut found = None;
    for n in 1..=50 {
        let name = if n == 1 { slug.clone() } else { format!("{slug}-{n}") };
        let task_dir = join(loc, &root, &name);
        let worktree = join(loc, &task_dir, &inner);
        let branch = custom_branch.clone().unwrap_or_else(|| format!("raya/{name}"));
        let listed = state.tasks.iter().any(|t| t.worktree == worktree || t.worktree == task_dir);
        let branch_taken = custom_branch.is_none() && mains.iter().any(|(_, m)| git::branch_exists(m, &branch));
        if listed || branch_taken {
            continue;
        }
        match std::fs::create_dir(host_view(loc, &task_dir)) {
            Ok(()) => {
                found = Some((task_dir, worktree, branch));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.into()),
        }
    }
    let (task_dir, worktree, branch) = found.ok_or_else(|| anyhow!("já existem tarefas demais com esse nome neste projeto"))?;
    if name_after_branch {
        title = branch_name(&branch);
    }
    // The folder first: a worktree git could not remove (a file still open on Windows) is
    // only forgotten by `prune` once its folder is gone, and only then can the branch go.
    let undo = |made: &[Location]| {
        remove_task_folder(loc, &task_dir);
        for m in made {
            git::worktree_prune(m);
            let _ = exec::run(m, "git", &["branch", "-D", &branch]);
        }
    };
    if let Err(e) = std::fs::create_dir(host_view(loc, &worktree)) {
        undo(&[]);
        return Err(e.into());
    }
    let mut touched: Vec<Location> = Vec::new();
    for r in &project.repos {
        let main = repo_location(project, &r.dir);
        let wt = join(loc, &worktree, &r.dir);
        // Even a failed `worktree add -b` may leave the branch behind: undo it there too.
        touched.push(main.clone());
        if let Err(e) = git::worktree_add(&main, &branch, &wt, &r.base_branch) {
            for (m, w) in touched.iter().zip(project.repos.iter()) {
                let _ = git::worktree_remove(m, &join(loc, &worktree, &w.dir));
            }
            undo(&touched);
            return Err(anyhow!("não deu para criar a cópia de {}: {e}", r.dir));
        }
        copy_env_files(&main, &wt);
    }
    copy_root_files(loc, &worktree);

    Ok(Task {
        id: uuid::Uuid::new_v4().to_string(),
        project_id: project.id.clone(),
        title,
        prompt: input.prompt.trim().to_string(),
        branch,
        worktree,
        agent: input.agent,
        port: allocate_port(state),
        install_deps: input.install_deps,
        created_at: at,
        started: false,
        own_session: true,
        draft: None,
        column,
        column_since: at,
        pinned: false,
        pr: None,
        in_project: false,
        after: None,
        repos: project.repos.clone(),
    })
}

/// Deletes a task's own folder (`<raya>/<project>/<task>`, the copied loose files and what is
/// left of the worktrees). Only a folder whose grandparent is Raya's own `raya` folder: never
/// anything of the user's.
fn remove_task_folder(loc: &Location, task_dir: &str) {
    let ours = parent_path(task_dir).and_then(parent_path).is_some_and(|raya| TASK_FOLDERS.contains(&folder_name(raya)));
    if !ours {
        return;
    }
    match loc {
        Location::Wsl { distro, .. } => {
            let _ = exec::wsl_sh(distro, r#"rm -rf "$1""#, &[task_dir]);
        }
        Location::Windows { .. } | Location::Local { .. } => {
            let _ = std::fs::remove_dir_all(task_dir);
        }
    }
}

/// Copies the loose files at the top of a project folder that groups repositories (not its
/// folders) into a task's copy of it: CLAUDE.md, AGENTS.md, docker-compose.yml, .env… Only
/// files under 1 MB; never overwrites.
fn copy_root_files(project: &Location, dest: &str) {
    const MAX: u64 = 1 << 20;
    match project {
        Location::Windows { path } | Location::Local { path } => {
            if let Ok(entries) = std::fs::read_dir(path) {
                for e in entries.flatten() {
                    // Through links, as the WSL side does (AGENTS.md -> CLAUDE.md is common).
                    let Ok(meta) = std::fs::metadata(e.path()) else { continue };
                    let to = Path::new(dest).join(e.file_name());
                    if meta.is_file() && meta.len() < MAX && !to.exists() {
                        let _ = std::fs::copy(e.path(), to);
                    }
                }
            }
        }
        Location::Wsl { distro, path } => {
            let script = r#"cd "$1" || exit 0; for f in * .[!.]* ..?*; do [ -f "$f" ] && [ ! -e "$2/$f" ] && [ "$(wc -c < "$f")" -lt 1048576 ] && cp -p "$f" "$2/$f"; done; true"#;
            let _ = exec::wsl_sh(distro, script, &[path, dest]);
        }
    }
}

/// Copies `.env*` files from the main checkout into the new worktree (never overwrites).
pub(crate) fn copy_env_files(repo: &Location, worktree: &str) {
    match repo {
        Location::Windows { path } | Location::Local { path } => {
            if let Ok(entries) = std::fs::read_dir(path) {
                for e in entries.flatten() {
                    let name = e.file_name().to_string_lossy().to_string();
                    if name.starts_with(".env") && e.path().is_file() {
                        let dest = Path::new(worktree).join(&name);
                        if !dest.exists() {
                            let _ = std::fs::copy(e.path(), dest);
                        }
                    }
                }
            }
        }
        Location::Wsl { distro, path } => {
            let script = r#"cd "$1" && for f in .env*; do [ -f "$f" ] && [ ! -e "$2/$f" ] && cp "$f" "$2/$f"; done; true"#;
            let _ = exec::wsl_sh(distro, script, &[path, worktree]);
        }
    }
}

pub fn remove_task(project: &Project, task: &Task) -> Result<()> {
    // A copy of several repositories: each worktree goes, then the task's folder (the loose
    // files copied from the project's top).
    // Decided by the task itself, whatever the project folder looks like now.
    if has_own_repos(task) {
        let mut first_err = None;
        for r in task_repos(project, task) {
            // A repository renamed or deleted since: nothing for git to do there; its copy
            // goes with the task's folder below. (Gone for sure: a WSL that does not answer
            // is an error below, not a reason to skip.)
            if exec::folder_gone(&r.main) {
                continue;
            }
            if let Err(e) = remove_worktree_at(&r.main, r.wt.path()) {
                first_err.get_or_insert(anyhow!("{}: {e}", r.dir));
            }
        }
        if let Some(e) = first_err {
            return Err(e);
        }
        if let Some(task_dir) = parent_path(&task.worktree) {
            remove_task_folder(&project.location, task_dir);
        }
        return Ok(());
    }
    // An idea that never started has nothing on disk.
    if !project.git || task.draft.is_some() || task.in_project || task.worktree == project.location.path() {
        return Ok(());
    }
    // The project folder was moved or deleted: git has nowhere to run and nothing to tidy. The
    // task leaves the list; its copy, if still on disk, is left alone.
    if exec::folder_gone(&project.location) {
        return Ok(());
    }
    let result = remove_worktree(project, task);
    // The task's own folder around the worktree goes too, once it is empty.
    if result.is_ok() && folder_name(&task.worktree) == folder_name(project.location.path()) {
        if let Some(parent) = Path::new(&host_view(&project.location, &task.worktree)).parent() {
            let _ = std::fs::remove_dir(parent);
        }
    }
    result
}

fn remove_worktree(project: &Project, task: &Task) -> Result<()> {
    remove_worktree_at(&project.location, &task.worktree)
}

fn remove_worktree_at(repo: &Location, worktree: &str) -> Result<()> {
    let mut result = git::worktree_remove(repo, worktree);
    if result.is_err() {
        // On Windows the agent's process may still be letting go of the folder: try once more.
        std::thread::sleep(std::time::Duration::from_millis(700));
        result = git::worktree_remove(repo, worktree);
    }
    match result {
        Ok(()) => Ok(()),
        Err(e) => {
            // Already gone (removed by hand, pruned, or half-removed by an earlier try):
            // nothing is left for git to delete, so the task can leave the list.
            let gone = crate::exec::folder_gone(&repo.with_path(worktree.to_string()));
            if gone || e.to_string().contains("is not a working tree") {
                git::worktree_prune(repo);
                Ok(())
            } else {
                Err(e)
            }
        }
    }
}

/// Writes the Claude Code settings file whose hooks report this task's status.
/// Returns the path to hand to `claude --settings`, in the task's own world.
fn claude_settings(loc: &Location, task_id: &str) -> Result<String> {
    let (inside, host) = raya_dir(loc)?;
    std::fs::create_dir_all(host_path(&host, "status"))?;
    std::fs::create_dir_all(host_path(&host, "settings"))?;
    let status_inside = join(loc, &join(loc, &inside, "status"), task_id);

    let hook = |state: &str| -> String {
        match loc {
            Location::Wsl { .. } | Location::Local { .. } => format!("printf {state} > '{status_inside}'"),
            Location::Windows { .. } => format!(
                "powershell -NoProfile -Command \"Set-Content -NoNewline -Path '{status_inside}' -Value {state}\""
            ),
        }
    };
    // Links: the end-of-turn report (with the final answer) for a lead waiting on this agent,
    // and the one-time note a lead picks up with its next prompt.
    let (turns, _) = crate::links::turns_file(loc, task_id)?;
    let (bus, _) = crate::links::bus_dir(loc, task_id)?;
    let notice = join(loc, &bus, "notice");
    let (save_turn, show_notice) = match loc {
        Location::Wsl { .. } | Location::Local { .. } => (
            format!("cat > '{turns}.tmp' && mv '{turns}.tmp' '{turns}'"),
            format!("f='{notice}'; if [ -f \"$f\" ]; then cat \"$f\"; rm -f \"$f\"; fi"),
        ),
        Location::Windows { .. } => (
            // Read as UTF-8 (Windows PowerShell would use the console's code page and garble
            // accents), written beside and moved into place so a reader never sees half of it.
            format!(
                "powershell -NoProfile -Command \"[IO.File]::WriteAllText('{turns}.tmp', (New-Object IO.StreamReader([Console]::OpenStandardInput(), [Text.Encoding]::UTF8)).ReadToEnd()); Move-Item -Force '{turns}.tmp' '{turns}'\""
            ),
            format!("powershell -NoProfile -Command \"if (Test-Path '{notice}') {{ Get-Content -Raw '{notice}'; Remove-Item '{notice}' }}\""),
        ),
    };
    let cmd = |c: String| serde_json::json!({ "type": "command", "command": c });
    let entry = |state: &str| serde_json::json!([{ "hooks": [cmd(hook(state))] }]);
    let mut settings = serde_json::json!({
        // Links: the lead runs `raya` without a prompt for each message. Only this command;
        // everything else keeps asking as usual.
        "permissions": { "allow": ["Bash(raya:*)", "Bash(raya *)"] },
        "hooks": {
            "UserPromptSubmit": [{ "hooks": [cmd(hook("working")), cmd(show_notice)] }],
            "PostToolUse": entry("working"),
            // Only a question to the user counts as waiting (not the reminder after a minute idle).
            "Notification": [{ "matcher": "permission_prompt|elicitation_dialog", "hooks": [cmd(hook("waiting"))] }],
            "Stop": [{ "hooks": [cmd(hook("done")), cmd(save_turn)] }],
        }
    });
    // Plan usage (5-hour session, week) for Raya's status bar; the user's own line still shows.
    if let Ok(Some(line)) = crate::usage::statusline(loc) {
        settings["statusLine"] = line;
    }
    std::fs::write(host_path(&host, &format!("settings/{task_id}.json")), serde_json::to_vec_pretty(&settings)?)?;
    // Start every run from a clean slate.
    let _ = std::fs::remove_file(host_path(&host, &format!("status/{task_id}")));
    Ok(join(loc, &join(loc, &inside, "settings"), &format!("{task_id}.json")))
}

/// Whether Claude Code has a saved conversation with this id (`~/.claude/projects/*/<id>.jsonl`).
fn claude_session_exists(loc: &Location, id: &str) -> bool {
    match loc {
        Location::Wsl { distro, .. } => {
            exec::wsl_sh(distro, r#"ls "$HOME"/.claude/projects/*/"$1".jsonl >/dev/null 2>&1"#, &[id]).is_ok()
        }
        Location::Windows { .. } | Location::Local { .. } => {
            let home = if matches!(loc, Location::Windows { .. }) { user_home_windows() } else { local_home() };
            std::fs::read_dir(host_path(&home, ".claude/projects"))
                .map(|dirs| dirs.flatten().any(|d| d.path().join(format!("{id}.jsonl")).is_file()))
                .unwrap_or(false)
        }
    }
}

/// Whether GitHub Copilot already keeps a conversation under this id (a folder or file named
/// after it in `session-state`).
fn copilot_session_exists(loc: &Location, id: &str) -> bool {
    match loc {
        Location::Wsl { distro, .. } => exec::wsl_sh(
            distro,
            r#"for f in "${COPILOT_HOME:-$HOME/.copilot}"/session-state/"$1"*; do [ -e "$f" ] && exit 0; done; exit 1"#,
            &[id],
        )
        .is_ok(),
        Location::Windows { .. } | Location::Local { .. } => {
            crate::hooks::copilot_dir(loc).is_ok_and(|dir| has_session(&host_path(&dir, "session-state"), id))
        }
    }
}

/// A folder holds an entry named after this session id (with or without an extension).
fn has_session(dir: &str, id: &str) -> bool {
    std::fs::read_dir(dir)
        .map(|entries| entries.flatten().any(|e| e.file_name().to_string_lossy().starts_with(id)))
        .unwrap_or(false)
}

/// Antigravity's settings for Raya's sessions only (`agy --settings <file>`, never saved in
/// the user's own settings): its notifications ring the terminal bell when it asks for
/// permission or an answer, which is how its card goes to "waiting".
fn agy_settings(loc: &Location) -> Result<String> {
    let (inside, host) = raya_dir(loc)?;
    std::fs::create_dir_all(&host)?;
    let text = "{\"notifications\": true}\n";
    let path = host_path(&host, "agy-settings.json");
    if std::fs::read_to_string(&path).ok().as_deref() != Some(text) {
        std::fs::write(&path, text)?;
    }
    Ok(join(loc, &inside, "agy-settings.json"))
}

pub(crate) fn install_command(loc: &Location, worktree: &str) -> Option<&'static str> {
    let has = |f: &str| Path::new(&host_view(loc, &join(loc, worktree, f))).exists();
    if !has("package.json") {
        return None;
    }
    Some(if has("pnpm-lock.yaml") {
        "pnpm install"
    } else if has("yarn.lock") {
        "yarn install"
    } else if has("bun.lockb") || has("bun.lock") {
        "bun install"
    } else {
        "npm install"
    })
}

/// Single-quotes a value for sh (WSL, Linux) or PowerShell (Windows).
fn quote(loc: &Location, s: &str) -> String {
    match loc {
        Location::Wsl { .. } | Location::Local { .. } => format!("'{}'", s.replace('\'', r"'\''")),
        Location::Windows { .. } => format!("'{}'", s.replace('\'', "''")),
    }
}

fn windows_shell() -> String {
    which_windows("pwsh").unwrap_or_else(|| "powershell.exe".into())
}

/// How to start a task's terminal: optional install, then the agent, then a normal shell.
///
/// `shared_folder`: another task with the same agent works in this same folder (projects
/// without git), so "the latest conversation here" may belong to that other task.
pub fn task_launch(project: &Project, task: &Task, resume: bool, shared_folder: bool) -> Result<Launch> {
    let loc = &project.location;
    if task.draft.is_some() {
        return Err(anyhow!("tarefa ainda não começou"));
    }
    // Every agent gets a status file to report into (Claude Code's and Gemini's hooks,
    // OpenCode's plugin, Codex's notify). Each run starts from a clean slate. Best effort:
    // without it the card just moves on terminal activity.
    let status_inside = if task.agent == Agent::Shell { None } else { prepare_status_file(loc, &task.id).ok() };
    // The first run gets the task description as its opening message. It travels in an
    // environment variable and is never pasted into the command text, so quotes, `$`,
    // typographic apostrophes or a leading dash in it cannot change the command.
    // Claude Code: the conversation is stored under the task's id, so "resume" is decided by
    // whether that conversation exists, not by whether a terminal was ever opened.
    // GitHub Copilot the same way.
    let own = matches!(task.agent, Agent::Claude | Agent::Copilot) && task.own_session;
    let resume = match (own, task.agent) {
        (true, Agent::Claude) => claude_session_exists(loc, &task.id),
        (true, Agent::Copilot) => copilot_session_exists(loc, &task.id),
        _ => resume,
    };
    let has_prompt = !resume && !task.prompt.is_empty() && task.agent != Agent::Shell;
    let (grab, as_arg, as_flag): (&str, &str, fn(&str) -> String) = match loc {
        Location::Wsl { .. } | Location::Local { .. } => ("p=$RAYA_PROMPT; unset RAYA_PROMPT", "-- \"$p\"", |flag| format!("{flag}=\"$p\"")),
        // Older PowerShell does not escape quotes inside an argument for native programs.
        Location::Windows { .. } => (
            "$p = $env:RAYA_PROMPT; Remove-Item Env:RAYA_PROMPT; if ($PSVersionTable.PSVersion -lt [version]'7.3' -or $PSNativeCommandArgumentPassing -eq 'Legacy') { $p = $p -replace '(\\\\*)\"', '$1$1\\\"' }",
            "-- $p",
            |flag| format!("\"{flag}=$p\""),
        ),
    };
    let agent_cmd = match task.agent {
        Agent::Claude => {
            let settings = claude_settings(loc, &task.id)?;
            let cont = match (own, resume) {
                (true, true) => format!("--resume {} ", task.id),
                (true, false) => format!("--session-id {} ", task.id),
                (false, true) => "--continue ".to_string(),
                (false, false) => String::new(),
            };
            let tail = if has_prompt { format!(" {as_arg}") } else { String::new() };
            Some(format!("claude {cont}--settings {}{tail}", quote(loc, &settings)))
        }
        // "Latest conversation in this folder" is only right when no other task of the same
        // agent shares the folder; otherwise open the agent and let the user pick.
        Agent::Codex if resume && shared_folder => Some("codex resume".to_string()), // no --last: let the user pick
        Agent::Gemini if resume && shared_folder => Some("gemini".to_string()),
        Agent::Opencode if resume && shared_folder => Some("opencode".to_string()),
        // Antigravity: "--continue" is the latest conversation of this folder.
        Agent::Antigravity => Some({
            let base = format!("agy --settings {}", quote(loc, &agy_settings(loc)?));
            if resume && shared_folder {
                base
            } else if resume {
                format!("{base} --continue")
            } else if has_prompt {
                format!("{base} {}", as_flag("--prompt-interactive"))
            } else {
                base
            }
        }),
        Agent::Codex => {
            // Codex calls `notify` at the end of each turn with a JSON report (final answer
            // included): links read it from the turns file, and the card moves to "done".
            // An approval request rings the terminal bell, which reads as "waiting".
            let notify = match loc {
                Location::Wsl { .. } | Location::Local { .. } => {
                    let (turns, _) = crate::links::turns_file(loc, &task.id)?;
                    format!(
                        r#"notify=['sh','-c','printf "%s" "$1" > "$0.tmp" && mv "$0.tmp" "$0"; [ -n "$RAYA_STATUS_FILE" ] && printf done > "$RAYA_STATUS_FILE"; exit 0','{turns}']"#
                    )
                }
                // The report Codex appends as the last argument lands after `#`: a comment,
                // never run.
                Location::Windows { .. } => "notify=['powershell.exe','-NoProfile','-NonInteractive','-Command','if ($env:RAYA_STATUS_FILE) { Set-Content -NoNewline -LiteralPath $env:RAYA_STATUS_FILE -Value done }; exit 0 #']".to_string(),
            };
            let notify = [
                notify.as_str(),
                "tui.notifications=['approval-requested']",
                "tui.notification_method='bel'",
                "tui.notification_condition='always'",
            ]
            .iter()
            .map(|v| format!(" -c {}", quote(loc, v)))
            .collect::<String>();
            Some(if resume {
                format!("codex{notify} resume --last")
            } else if has_prompt {
                format!("codex{notify} {as_arg}")
            } else {
                format!("codex{notify}")
            })
        }
        Agent::Gemini => Some(if resume {
            "gemini --resume latest".to_string()
        } else if has_prompt {
            format!("gemini {}", as_flag("--prompt-interactive"))
        } else {
            "gemini".to_string()
        }),
        Agent::Opencode => Some(if resume {
            "opencode --continue".to_string()
        } else if has_prompt {
            format!("opencode {}", as_flag("--prompt"))
        } else {
            "opencode".to_string()
        }),
        // GitHub Copilot: `--session-id` with the task's id (a UUID) starts a conversation
        // under that id the first time and resumes that same one later, even when other
        // tasks share the folder.
        Agent::Copilot => Some({
            let session = if own {
                format!("copilot --session-id={}", task.id)
            } else if resume && !shared_folder {
                "copilot --continue".to_string()
            } else if resume {
                "copilot --resume".to_string() // a picker
            } else {
                "copilot".to_string()
            };
            if has_prompt {
                format!("{session} {}", as_flag("--interactive"))
            } else {
                session
            }
        }),
        Agent::Shell => None,
    };
    // Dependencies: in the task's folder, or in each repository of a copy of several.
    let installs: Vec<String> = if !task.install_deps || resume {
        vec![]
    } else if task.repos.is_empty() || task.in_project {
        install_command(loc, &task.worktree).map(String::from).into_iter().collect()
    } else {
        task.repos
            .iter()
            .filter_map(|r| {
                install_command(loc, &join(loc, &task.worktree, &r.dir)).map(|cmd| match loc {
                    Location::Windows { .. } => format!("Push-Location {}; {cmd}; Pop-Location", quote(loc, &r.dir)),
                    Location::Wsl { .. } | Location::Local { .. } => format!("(cd {} && {cmd})", quote(loc, &r.dir)),
                })
            })
            .collect()
    };
    let grab = if has_prompt { Some(grab.to_string()) } else { None };
    // Runs whatever way the agent ended, a missing command included.
    let ended = status_inside.as_ref().filter(|_| agent_cmd.is_some()).map(|_| match loc {
        Location::Wsl { .. } | Location::Local { .. } => format!(r#": > "$RAYA_STATUS_FILE{ENDED}""#),
        Location::Windows { .. } => format!("New-Item -Force -ItemType File -Path ($env:RAYA_STATUS_FILE + '{ENDED}') | Out-Null"),
    });
    let steps: Vec<String> = grab.into_iter().chain(installs).chain(agent_cmd).collect();
    let steps = match (loc, ended) {
        // In PowerShell, a Ctrl+C that kills the agent also cancels what comes after it. In
        // WSL and Linux it ends the whole script, and the terminal closes.
        (Location::Windows { .. }, Some(e)) => vec![format!("try {{ {} }} finally {{ {e} }}", steps.join("; "))],
        (_, e) => steps.into_iter().chain(e).collect(),
    };

    let mut env = task_env(loc, task);
    if let Location::Windows { .. } = loc {
        // The `raya` command for links (Git Bash runs it; it is a sh script).
        // The PATH Windows has now, so an agent installed after Raya started is found too.
        let (_, win) = raya_dir(loc)?;
        env.push(("PATH".into(), format!(r"{win}\bin;{}", exec::windows_path())));
    }
    if has_prompt {
        env.push(("RAYA_PROMPT".to_string(), task.prompt.clone()));
    }
    if let Some(file) = status_inside {
        env.push(("RAYA_STATUS_FILE".to_string(), file));
        // Whose terminal this is: a hook of another agent run by hand in here stays quiet.
        env.push(("RAYA_AGENT".to_string(), task.agent.command().unwrap_or("").to_string()));
    }

    // WSL and Linux: the steps, then the user's normal shell stays open in the terminal.
    let posix_script = || {
        // The `raya` command for links.
        let mut parts = vec![r#"export PATH="$HOME/.raya/bin:$PATH""#.to_string()];
        parts.extend(steps.clone());
        parts.push(r#"exec "${SHELL:-bash}" -l"#.to_string());
        parts.join("; ")
    };
    Ok(match loc {
        Location::Wsl { distro, .. } => {
            let script = posix_script();
            if let Some(b) = wsl_browser(loc) {
                env.push(("BROWSER".into(), b));
            }
            env.push(wslenv(&env));
            Launch {
                program: "wsl.exe".into(),
                args: vec!["-d".into(), distro.clone(), "--cd".into(), task.worktree.clone(), "--exec".into(), exec::wsl_shell(distro), "-lic".into(), script],
                cwd: None,
                env,
            }
        }
        Location::Local { .. } => Launch {
            program: exec::local_shell(),
            args: vec!["-lic".into(), posix_script()],
            cwd: Some(task.worktree.clone()),
            env,
        },
        Location::Windows { .. } => {
            let mut args = vec!["-NoLogo".to_string(), "-NoExit".to_string()];
            if !steps.is_empty() {
                args.push("-Command".into());
                args.push(steps.join("; "));
            }
            Launch { program: windows_shell(), args, cwd: Some(task.worktree.clone()), env }
        }
    })
}

/// What every terminal of a task gets: its dev-server port and its id. A worktree named like
/// the project also gets a Docker Compose project name of its own, so `docker compose up` in a
/// task never takes over the containers of the project folder or of another task.
fn task_env(loc: &Location, task: &Task) -> Vec<(String, String)> {
    let mut env = vec![("PORT".to_string(), task.port.to_string()), ("RAYA_TASK_ID".to_string(), task.id.clone())];
    if let Some(name) = compose_name(loc, task) {
        env.push(("COMPOSE_PROJECT_NAME".to_string(), name));
    }
    env
}

fn compose_name(loc: &Location, task: &Task) -> Option<String> {
    let own_folder = !task.in_project && !task.branch.is_empty() && task.worktree != loc.path();
    let named_like_project = folder_name(&task.worktree) == folder_name(loc.path());
    if !(own_folder && named_like_project) {
        return None;
    }
    // `<raya>/<project>/<task>/<name>`: the two folders above the worktree are unique per task.
    let task_dir = parent_path(&task.worktree)?;
    let project_dir = parent_path(task_dir)?;
    let raw = format!("{}-{}", folder_name(project_dir), folder_name(task_dir)).to_lowercase();
    let name: String = raw.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' || c == '-' { c } else { '-' }).collect();
    let name = name.trim_start_matches(['-', '_']).to_string();
    (!name.is_empty()).then_some(name)
}

fn parent_path(path: &str) -> Option<&str> {
    let trimmed = path.trim_end_matches(['/', '\\']);
    trimmed.rfind(['/', '\\']).map(|i| &trimmed[..i])
}

/// `$BROWSER` for a WSL terminal: Raya's helper that opens links in Windows (see links.rs).
/// Unless the user already set one on the Windows side; one set in their shell profile wins
/// anyway, since the profile runs after this.
fn wsl_browser(loc: &Location) -> Option<String> {
    if std::env::var("BROWSER").is_ok_and(|b| !b.is_empty()) {
        return None;
    }
    let (inside, _) = raya_dir(loc).ok()?;
    Some(format!("{inside}/bin/raya-open"))
}

/// Lets those variables cross from Windows into WSL.
fn wslenv(env: &[(String, String)]) -> (String, String) {
    let current = std::env::var("WSLENV").unwrap_or_default();
    let mut extra = String::from("PORT/u:RAYA_TASK_ID/u:RAYA_PROMPT/u:RAYA_STATUS_FILE/u:RAYA_AGENT/u");
    if env.iter().any(|(k, _)| k == "COMPOSE_PROJECT_NAME") {
        extra.push_str(":COMPOSE_PROJECT_NAME/u");
    }
    if env.iter().any(|(k, _)| k == "BROWSER") {
        extra.push_str(":BROWSER/u");
    }
    ("WSLENV".into(), if current.is_empty() { extra.into() } else { format!("{current}:{extra}") })
}

/// A plain shell in a folder, on the project's side. Opened for a task, it gets the task's
/// port and id like the agent's terminal does.
pub fn shell_launch(loc: &Location, folder: &str, task: Option<&Task>) -> Launch {
    let mut env = task.map(|t| task_env(loc, t)).unwrap_or_default();
    match loc {
        Location::Wsl { distro, .. } => {
            if let Some(b) = wsl_browser(loc) {
                env.push(("BROWSER".into(), b));
            }
            if !env.is_empty() {
                env.push(wslenv(&env));
            }
            Launch {
                program: "wsl.exe".into(),
                args: vec!["-d".into(), distro.clone(), "--cd".into(), folder.to_string()],
                cwd: None,
                env,
            }
        }
        Location::Windows { .. } => {
            env.push(("PATH".into(), exec::windows_path()));
            Launch { program: windows_shell(), args: vec!["-NoLogo".into()], cwd: Some(folder.to_string()), env }
        }
        Location::Local { .. } => {
            let shell = std::env::var("SHELL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "bash".into());
            Launch { program: shell, args: vec!["-l".into()], cwd: Some(folder.to_string()), env }
        }
    }
}

/// Which agent CLIs are installed on the project's side.
pub fn available_agents(loc: &Location) -> Vec<Agent> {
    let all = [Agent::Claude, Agent::Codex, Agent::Antigravity, Agent::Gemini, Agent::Opencode, Agent::Copilot];
    match loc {
        Location::Windows { .. } => {
            all.into_iter().filter(|a| a.command().and_then(which_windows).is_some()).collect()
        }
        Location::Wsl { distro, .. } => {
            // A login, interactive shell sees the same PATH the agent's terminal will (nvm, ~/.local/bin…).
            let script = "for c in claude codex agy gemini opencode copilot; do command -v $c >/dev/null 2>&1 && echo $c; done; true";
            let mut cmd = exec::hidden(std::process::Command::new("wsl.exe"));
            cmd.args(["-d", distro, "--exec", &exec::wsl_shell(distro), "-lic", script]);
            let Ok(out) = cmd.output() else {
                return vec![];
            };
            let text = String::from_utf8_lossy(&out.stdout).to_string();
            all.into_iter().filter(|a| text.lines().any(|l| Some(l.trim()) == a.command())).collect()
        }
        Location::Local { .. } => {
            // The same shell the agent's terminal uses, so the same PATH.
            let script = "for c in claude codex agy gemini opencode copilot; do command -v $c >/dev/null 2>&1 && echo $c; done; true";
            let Ok(out) = std::process::Command::new(exec::local_shell()).args(["-lic", script]).output() else {
                return vec![];
            };
            let text = String::from_utf8_lossy(&out.stdout).to_string();
            all.into_iter().filter(|a| text.lines().any(|l| Some(l.trim()) == a.command())).collect()
        }
    }
}

/// The official one-line installer of an agent, for the project's side. None: no one-line
/// installer there.
pub fn agent_installer(loc: &Location, agent: Agent) -> Option<&'static str> {
    let unix = !matches!(loc, Location::Windows { .. });
    Some(match (agent, unix) {
        (Agent::Claude, true) => "curl -fsSL https://claude.ai/install.sh | bash",
        (Agent::Claude, false) => "irm https://claude.ai/install.ps1 | iex",
        (Agent::Codex, true) => "curl -fsSL https://chatgpt.com/codex/install.sh | sh",
        (Agent::Codex, false) => "irm https://chatgpt.com/codex/install.ps1 | iex",
        (Agent::Gemini, _) => "npm install -g @google/gemini-cli",
        (Agent::Opencode, true) => "curl -fsSL https://opencode.ai/v2/install | bash",
        (Agent::Opencode, false) => "npm install -g @opencode/cli",
        (Agent::Copilot, true) => "curl -fsSL https://gh.io/copilot-install | bash",
        (Agent::Copilot, false) => "winget install GitHub.Copilot",
        (Agent::Antigravity, true) => "curl -fsSL https://antigravity.google/cli/install.sh | bash",
        (Agent::Antigravity, false) => "irm https://antigravity.google/cli/install.ps1 | iex",
        (Agent::Shell, _) => return None,
    })
}

/// A terminal that runs an agent's installer in the user's home folder, in the same shell the
/// agents' terminals use (so the same PATH), and ends when it is done.
pub fn install_launch(loc: &Location, agent: Agent) -> Result<Launch> {
    let cmd = agent_installer(loc, agent).ok_or_else(|| anyhow!("este agente não tem instalador"))?.to_string();
    Ok(match loc {
        Location::Wsl { distro, .. } => Launch {
            program: "wsl.exe".into(),
            args: vec!["-d".into(), distro.clone(), "--cd".into(), "~".into(), "--exec".into(), exec::wsl_shell(distro), "-lic".into(), cmd],
            cwd: None,
            env: vec![],
        },
        Location::Local { .. } => Launch { program: exec::local_shell(), args: vec!["-lic".into(), cmd], cwd: Some(local_home()), env: vec![] },
        Location::Windows { .. } => Launch {
            program: windows_shell(),
            args: vec!["-NoLogo".into(), "-ExecutionPolicy".into(), "Bypass".into(), "-Command".into(), cmd],
            cwd: Some(user_home_windows()),
            env: vec![("PATH".into(), exec::windows_path())],
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(agent: Agent, location: Location, prompt: &str) -> (Project, Task) {
        let project = Project { id: "p".into(), name: "shop".into(), location, base_branch: "main".into(), git: true, board: Default::default(), repos: vec![] };
        let task = Task {
            id: "t1".into(),
            project_id: "p".into(),
            title: "x".into(),
            prompt: prompt.into(),
            branch: "raya/x".into(),
            worktree: "/home/dev/raya/shop/x".into(),
            agent,
            port: 3100,
            install_deps: false,
            created_at: 0,
            started: false,
            own_session: true,
            draft: None,
            column: String::new(),
            column_since: 0,
            pinned: false,
            pr: None,
            in_project: false,
            after: None,
            repos: vec![],
        };
        (project, task)
    }

    #[test]
    fn the_prompt_never_enters_the_command_text() {
        let nasty = "-don\u{2019}t; say \"hi\" $(reboot) `x` 'y'";
        // Codex and Antigravity on WSL ask the distro for its home folder; CI machines have no WSL.
        let has_wsl = crate::exec::wsl_home("Ubuntu").is_ok();
        let mut locations = vec![
            Location::Wsl { distro: "Ubuntu".into(), path: "/home/dev/shop".into() },
            Location::Windows { path: r"C:\shop".into() },
        ];
        if cfg!(unix) {
            locations.push(Location::Local { path: "/home/dev/shop".into() });
        }
        for location in locations {
            for agent in [Agent::Codex, Agent::Gemini, Agent::Opencode, Agent::Copilot, Agent::Antigravity] {
                if !has_wsl && matches!(agent, Agent::Codex | Agent::Antigravity) && matches!(location, Location::Wsl { .. }) {
                    continue;
                }
                let (project, task) = sample(agent, location.clone(), nasty);
                let launch = task_launch(&project, &task, false, false).unwrap();
                assert!(launch.args.iter().all(|a| !a.contains("reboot")), "{:?}", launch.args);
                assert!(launch.env.iter().any(|(k, v)| k == "RAYA_PROMPT" && v == nasty));
                // Reopening never sends the prompt again. (Copilot, like Claude Code, decides
                // that by its own conversation on disk: see copilot_keeps_one_conversation_per_task.)
                if agent != Agent::Copilot {
                    let again = task_launch(&project, &task, true, false).unwrap();
                    assert!(again.env.iter().all(|(k, _)| k != "RAYA_PROMPT"));
                }
                if std::env::var("RAYA_PRINT").is_ok() {
                    println!("{}", launch.args.last().unwrap());
                }
            }
        }
    }

    #[test]
    fn copilot_keeps_one_conversation_per_task() {
        let location = Location::Windows { path: r"C:\shop".into() };
        let (project, mut task) = sample(Agent::Copilot, location, "fix the login");
        task.id = uuid::Uuid::new_v4().to_string(); // no conversation under it yet
        let first = task_launch(&project, &task, false, false).unwrap();
        let script = first.args.last().unwrap();
        assert!(script.contains(&format!("copilot --session-id={} \"--interactive=$p\"", task.id)), "{script}");
        // A conversation under that id is resumed, prompt or not, whatever "started" says.
        let dir = std::env::temp_dir().join(format!("raya-copilot-sessions-{}", std::process::id()));
        std::fs::create_dir_all(dir.join(&task.id)).unwrap();
        assert!(has_session(&dir.to_string_lossy(), &task.id));
        assert!(!has_session(&dir.to_string_lossy(), "0cb916db-26aa-40f2-86b5-1ba81b225fd2"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ideas_leave_nothing_on_disk() {
        let dir = std::env::temp_dir().join(format!("raya-draft-{}", std::process::id()));
        let path = dir.join("nope").to_string_lossy().to_string();
        let location = if cfg!(windows) { Location::Windows { path: path.clone() } } else { Location::Local { path: path.clone() } };
        let (project, _) = sample(Agent::Gemini, location, "");
        let input = NewTask {
            project_id: "p".into(),
            prompt: "Trocar o logo\ncom calma".into(),
            agent: Agent::Gemini,
            branch: Some(" feat/logo ".into()),
            existing_branch: true,
            install_deps: true,
            draft: true,
            in_project: false,
            after: None,
        };
        let draft = create_draft(&project, &input);
        assert_eq!((draft.port, draft.branch.as_str(), draft.worktree.as_str()), (0, "", ""));
        assert_eq!(draft.title, "Trocar o logo");
        assert_eq!(draft.column, "backlog");
        assert_eq!(draft.draft, Some(Draft { branch: Some("feat/logo".into()), existing_branch: true, install_deps: true }));
        assert!(!dir.exists());
        // Deleting it touches nothing either (the project folder does not even exist).
        remove_task(&project, &draft).unwrap();
        // It has no terminal until it starts.
        assert!(task_launch(&project, &draft, false, false).is_err());
        let blank = create_draft(&project, &NewTask { prompt: " ".into(), branch: None, ..input });
        assert_eq!(blank.title, "");
    }

    #[test]
    fn short_task_names() {
        assert_eq!(task_slug("Trocar o texto do botão de finalizar compra"), "trocar-texto-botao-finalizar");
        assert_eq!(task_slug("teste gemini: responda apenas ok."), "teste-gemini-responda-apenas");
        assert_eq!(task_slug("a de o"), "a-de-o");
        assert_eq!(task_slug("feat/novo-checkout"), "feat-novo-checkout");
        assert_eq!(task_slug("Añadir botón"), "anadir-boton");
        assert_eq!(folder_name("/home/dev/shop/"), "shop");
        assert_eq!(folder_name(r"C:\code\docs-site"), "docs-site");
    }

    #[test]
    fn compose_name_only_for_worktrees_named_like_the_project() {
        let (project, mut task) = sample(Agent::Claude, Location::Wsl { distro: "Ubuntu".into(), path: "/home/dev/shop".into() }, "");
        task.branch = "raya/teste-gemini".into();
        task.worktree = "/home/dev/raya/shop/teste-gemini/shop".into();
        assert_eq!(compose_name(&project.location, &task).as_deref(), Some("shop-teste-gemini"));
        // Two tasks whose names share a long beginning still get different names.
        task.worktree = "/home/dev/raya/customer-portal-frontend-web/fix-login-page/customer-portal-frontend-web".into();
        let a = compose_name(&Location::Wsl { distro: "U".into(), path: "/w/customer-portal-frontend-web".into() }, &task);
        task.worktree = "/home/dev/raya/customer-portal-frontend-web/fix-login-modal/customer-portal-frontend-web".into();
        let b = compose_name(&Location::Wsl { distro: "U".into(), path: "/w/customer-portal-frontend-web".into() }, &task);
        assert_eq!(a.as_deref(), Some("customer-portal-frontend-web-fix-login-page"));
        assert_ne!(a, b);
        task.worktree = "/home/dev/raya/shop/teste-gemini/shop".into();
        // Older tasks (folder named after the task) keep the name Compose already gave them.
        task.worktree = "/home/dev/raya/shop/teste-gemini".into();
        assert_eq!(compose_name(&project.location, &task), None);
        // Right in the project: the project's own name.
        task.worktree = "/home/dev/shop".into();
        task.in_project = true;
        assert_eq!(compose_name(&project.location, &task), None);
    }

    #[test]
    fn slugs() {
        assert_eq!(slugify("Adicionar Pix no checkout!"), "adicionar-pix-no-checkout");
        assert_eq!(slugify("  Ação & Reação  "), "acao-reacao");
        assert_eq!(slugify("***"), "tarefa");
    }
}
