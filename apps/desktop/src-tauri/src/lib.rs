mod bus;
mod memory;
mod crash;
mod deals;
mod md;
mod plans;
mod voice;

use raya_core::board;
use raya_core::exec;
use raya_core::git::{self, FileChange};
use raya_core::helper;
use raya_core::hooks;
use raya_core::store::Store;
use raya_core::tasks::{self, Launch, NewTask};
use raya_core::{Agent, AppState, Column, Link, Location, PrInfo, PrState, Project, Settings, Task};
use raya_pty::{PtyManager, SpawnSpec};
use serde::Serialize;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant, SystemTime};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_updater::UpdaterExt;

type CmdResult<T> = Result<T, String>;

fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

struct App {
    store: Store,
    /// The folder with the pictures agents showed for the user to judge.
    looks: String,
    state: Mutex<AppState>,
    pty: PtyManager,
    /// task id -> status file Windows can read.
    watched: Mutex<HashMap<String, String>>,
    /// task id -> last status seen.
    statuses: Mutex<HashMap<String, String>>,
    /// Agents without hooks: task id -> terminal activity, read to guess working / waiting.
    activity: Mutex<HashMap<String, Activity>>,
    /// Task id -> its open agent terminal (the one links type into).
    agent_terms: Mutex<HashMap<String, String>>,
    /// Task id -> what its agent terminal shows, kept up to date (links read answers from it
    /// for agents that do not report them, and check it before typing into a terminal).
    screens: Mutex<HashMap<String, vt100::Parser>>,
    bus: Mutex<bus::Bus>,
    handle: Mutex<Option<AppHandle>>,
    /// Backlog cards being started right now (a second start of the same card is refused).
    starting: Mutex<HashSet<String>>,
    /// Pull request lookups waiting for the one worker that runs them.
    pr: Mutex<PrQueue>,
    /// What the changes panel and the diff window are showing.
    changes_turn: helper::Turn,
    diff_turn: helper::Turn,
    /// Projects whose deals are being tested on the base branch now.
    checking: Mutex<HashSet<String>>,
    /// The window is in English.
    english: std::sync::atomic::AtomicBool,
}

#[derive(Default)]
struct PrQueue {
    queue: VecDeque<String>,
    /// The worker thread is alive (it exits when the queue is empty).
    running: bool,
    /// Side ("windows", "wsl:<distro>", "local") -> `gh` signed in, and when that was checked.
    gh_auth: HashMap<String, (bool, Instant)>,
    /// Side and Azure DevOps organisation -> when `az` was found missing or not signed in there.
    az_off: HashMap<String, Instant>,
    /// Task id -> when its branch was last found to have no pull request.
    none_found: HashMap<String, u64>,
}

struct Activity {
    last_output: Instant,
    bell: bool,
    /// When that bell rang.
    bell_at: Option<Instant>,
    /// An agent that also rings at the end of a turn (Antigravity): its bell waits a moment,
    /// so the "done" its hook writes at the same time wins and the card never flickers.
    settle_bell: bool,
    scan: raya_core::bell::BellScan,
    /// When the user last typed in the terminal, and last pressed Enter in it.
    input_at: Option<Instant>,
    submit_at: Option<Instant>,
    /// Set when a bell was reported as "waiting": output that is part of the same screen
    /// update must not flip the task back to "working" (and notify twice).
    held: Option<Instant>,
    /// A task with no agent of its own ("terminal only"): output means busy, quiet means idle,
    /// a bell means nothing, and the echo of what the user types is not work.
    plain: bool,
    /// What the agent last wrote to its status file (hooks, plugin or notify), and when the
    /// app saw it. Once an agent reports, its report wins over the activity guess.
    file_status: Option<String>,
    file_mtime: Option<SystemTime>,
    file_at: Instant,
}

impl Activity {
    fn new() -> Self {
        Activity {
            last_output: Instant::now(),
            bell: false,
            bell_at: None,
            settle_bell: false,
            scan: Default::default(),
            input_at: None,
            submit_at: None,
            held: None,
            plain: false,
            file_status: None,
            file_mtime: None,
            file_at: Instant::now(),
        }
    }
}

/// After this long with no output, an agent without hooks is taken to be waiting for you.
const QUIET_AFTER: Duration = Duration::from_millis(2500);
/// An agent of a plan that said nothing this long after its terminal opened is stopped at a
/// screen of its own.
const SILENT_START: Duration = Duration::from_secs(15);

impl App {
    fn new(store: Store, looks: String, state: AppState, handle: Option<AppHandle>) -> Self {
        App {
            store,
            looks,
            state: Mutex::new(state),
            pty: PtyManager::new(),
            watched: Default::default(),
            statuses: Default::default(),
            activity: Default::default(),
            agent_terms: Default::default(),
            screens: Default::default(),
            bus: Default::default(),
            handle: Mutex::new(handle),
            starting: Default::default(),
            checking: Default::default(),
            english: Default::default(),
            pr: Default::default(),
            changes_turn: Default::default(),
            diff_turn: Default::default(),
        }
    }

    fn save(&self, state: &AppState) -> CmdResult<()> {
        self.store.save(state).map_err(err)
    }

    fn project_and_task(&self, task_id: &str) -> CmdResult<(Project, Task)> {
        let st = self.state.lock().unwrap();
        let task = st.tasks.iter().find(|t| t.id == task_id).cloned().ok_or("tarefa não encontrada")?;
        let project = st.projects.iter().find(|p| p.id == task.project_id).cloned().ok_or("projeto não encontrado")?;
        Ok((project, task))
    }

    /// Like `project_and_task`, for what needs the task's folder: a backlog card has none yet.
    fn started_task(&self, task_id: &str) -> CmdResult<(Project, Task)> {
        let (project, task) = self.project_and_task(task_id)?;
        if task.draft.is_some() {
            return Err(NOT_STARTED.into());
        }
        Ok((project, task))
    }
}

const NOT_STARTED: &str = "tarefa ainda não começou";

fn now_secs() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

#[derive(Serialize)]
struct StateView {
    projects: Vec<Project>,
    tasks: Vec<Task>,
    statuses: HashMap<String, String>,
    distros: Vec<String>,
    settings: Settings,
    links: Vec<bus::LinkView>,
    /// Task id -> short name agents use for it (@name).
    handles: HashMap<String, String>,
    links_paused: bool,
    plans: Vec<raya_core::plan::Plan>,
    deals: deals::View,
    /// Installed from the Microsoft Store: updates come from the Store, not from the app.
    packaged: bool,
    /// "windows", "linux" or "macos": the interface shows WSL only on Windows.
    platform: &'static str,
}

#[derive(Serialize, Clone)]
struct StatusEvent {
    task_id: String,
    status: String,
}

/// `task-column`: a card moved (or lost its hand-placed mark).
#[derive(Serialize, Clone)]
struct ColumnEvent {
    task_id: String,
    column: String,
    column_since: u64,
    pinned: bool,
}

impl ColumnEvent {
    fn of(t: &Task) -> Self {
        ColumnEvent { task_id: t.id.clone(), column: t.column.clone(), column_since: t.column_since, pinned: t.pinned }
    }
}

/// `task-pr`: the pull request of a task's branch changed.
#[derive(Serialize, Clone)]
struct PrEvent {
    task_id: String,
    pr: Option<PrInfo>,
}

#[derive(Serialize, Clone)]
struct ExitEvent {
    id: String,
    code: Option<u32>,
}

#[tauri::command]
async fn get_state(app: State<'_, App>) -> CmdResult<StateView> {
    let deals = deals::view(&app);
    let st = app.state.lock().unwrap().clone();
    Ok(StateView {
        deals,
        projects: st.projects.clone(),
        tasks: st.tasks.clone(),
        statuses: app.statuses.lock().unwrap().clone(),
        distros: if cfg!(windows) { exec::wsl_distros() } else { vec![] },
        links: bus::views(&app, &st.links),
        handles: raya_core::links::handles(&st.tasks),
        links_paused: st.links_paused,
        plans: st.plans,
        packaged: memory::packaged(),
        platform: std::env::consts::OS,
        settings: st.settings,
    })
}

/// `mode`: None = must be a git repo; "init" = make the folder a git repo first; "plain" = use it without git.
/// A folder that is not a repo and has no mode fails with the error text `NOT_GIT`.
#[tauri::command]
async fn add_project(app: State<'_, App>, path: String, distro: Option<String>, mode: Option<String>) -> CmdResult<Project> {
    let path = path.trim().to_string();
    // In the Linux app every folder is on this machine; "~" is the user's home.
    // On Windows, a Linux path typed by hand ("/home/me/app" or "~/app") belongs to the chosen WSL distro.
    let picked = if !cfg!(windows) {
        let local = match path.strip_prefix('~') {
            Some(rest) => format!("{}{}", exec::local_home(), rest),
            None => path.clone(),
        };
        exec::location_from_picked(&local)
    } else if path.starts_with('/') || path.starts_with('~') {
        let distro = distro.or_else(|| exec::wsl_distros().into_iter().next()).ok_or("nenhuma distro WSL encontrada")?;
        let linux = if let Some(rest) = path.strip_prefix('~') {
            format!("{}{}", exec::wsl_home(&distro).map_err(err)?, rest)
        } else {
            path.clone()
        };
        // "/home/me/app/" and "/home/me/app" are the same folder (and the same project).
        let trimmed = linux.trim_end_matches('/');
        let linux = if trimmed.is_empty() { "/".to_string() } else { trimmed.to_string() };
        Location::Wsl { distro, path: linux }
    } else {
        exec::location_from_picked(&path)
    };
    // Asked outright on WSL: a command "run in" a folder that is not there runs in the home
    // folder instead, and git would then look at (or `git init`) the wrong place.
    if matches!(picked, Location::Wsl { .. }) && !exec::folder_exists(&picked) {
        return Err(if exec::folder_gone(&picked) { "pasta não encontrada" } else { "não deu para acessar o WSL agora. Tente de novo em instantes" }.into());
    }
    if let Location::Windows { path } | Location::Local { path } = &picked {
        if !std::path::Path::new(path).is_dir() {
            return Err("pasta não encontrada".into());
        }
    }

    // A repository without any commit cannot have worktrees yet: treat it like a plain folder
    // and offer the same choice (make the first commit, or use it without git).
    let mut repos = Vec::new();
    let (location, branch, git) = match git::repo_info(&picked).ok().filter(|_| git::has_commits(&picked)) {
        Some(info) => (picked.with_path(info.toplevel.clone()), info.branch, true),
        // A folder that groups repositories (front/, back/…): taken as it is, no question.
        None if mode.is_none() && {
            repos = git::sub_repos(&picked).unwrap_or_default();
            !repos.is_empty()
        } =>
        {
            (picked.clone(), String::new(), false)
        }
        None => match mode.as_deref() {
            Some("init") => {
                git::init_repo(&picked).map_err(err)?;
                let info = git::repo_info(&picked).map_err(err)?;
                (picked.with_path(info.toplevel.clone()), info.branch, true)
            }
            Some("plain") => (picked.clone(), String::new(), false),
            _ => return Err("NOT_GIT".into()),
        },
    };
    if git && branch == "HEAD" {
        return Err("este repositório não está em nenhuma branch agora (HEAD solto). Faça checkout de uma branch e adicione de novo".into());
    }
    let name = location.path().trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("projeto").to_string();
    let mut st = app.state.lock().unwrap();
    if st.projects.iter().any(|p| p.location == location) {
        return Err("esse projeto já está na lista".into());
    }
    let project = Project { id: uuid::Uuid::new_v4().to_string(), name, location, base_branch: branch, git, board: Default::default(), repos };
    st.projects.push(project.clone());
    app.save(&st)?;
    Ok(project)
}

#[tauri::command]
async fn save_settings(app: State<'_, App>, settings: Settings) -> CmdResult<()> {
    let mut st = app.state.lock().unwrap();
    raya_core::usage::set_enabled(settings.claude_usage);
    st.settings = settings;
    app.save(&st)
}

#[tauri::command]
async fn remove_project(app: State<'_, App>, project_id: String) -> CmdResult<()> {
    // Removes the project and its tasks from Raya's list only. Nothing on disk is touched:
    // the project folder, the task worktrees and their branches stay where they are.
    let mut st = app.state.lock().unwrap();
    let gone = st.projects.iter().find(|p| p.id == project_id).cloned();
    st.tasks.retain(|t| t.project_id != project_id);
    st.projects.retain(|p| p.id != project_id);
    let tasks: Vec<String> = st.tasks.iter().map(|t| t.id.clone()).collect();
    st.links.retain(|l| tasks.contains(&l.from) && tasks.contains(&l.to));
    st.plans.retain(|p| p.project_id != project_id);
    st.deals.retain(|d| d.project_id != project_id);
    st.allowed.retain(|a| a.project_id != project_id);
    app.save(&st)?;
    bus::prune(&app, &st);
    drop(st);
    // Raya's own copy, where it ran the tests, is of no use to anybody now.
    if let Some(p) = gone {
        std::thread::spawn(move || raya_core::deals::drop_copy(&p));
    }
    Ok(())
}

#[tauri::command]
async fn list_branches(handle: AppHandle, project_id: String) -> CmdResult<Vec<String>> {
    aside(handle, move |app| {
        let loc = {
            let st = app.state.lock().unwrap();
            st.projects.iter().find(|p| p.id == project_id).map(|p| p.location.clone()).ok_or("projeto não encontrado")?
        };
        git::branches(&loc).map_err(err)
    })
    .await
}

/// `input.draft`: only write the idea down as a backlog card (nothing on disk yet).
#[tauri::command]
async fn create_task(app: State<'_, App>, input: NewTask) -> CmdResult<Task> {
    if input.draft {
        // Waiting for another task: remember where the base branch is now, so only that
        // task's work arriving later counts.
        let wait = match input.after.as_deref() {
            Some(id) => {
                let project = app.state.lock().unwrap().projects.iter().find(|p| p.id == input.project_id).cloned().ok_or("projeto não encontrado")?;
                let base = git::commit_of(&project.location, &project.base_branch)
                    .ok_or_else(|| format!("não deu para ler a branch {} do projeto", project.base_branch))?;
                Some(raya_core::After { task: id.to_string(), base })
            }
            None => None,
        };
        let mut st = app.state.lock().unwrap();
        let project = st.projects.iter().find(|p| p.id == input.project_id).cloned().ok_or("projeto não encontrado")?;
        let mut task = tasks::create_draft(&project, &input);
        if let Some(w) = wait {
            if !st.tasks.iter().any(|t| t.id == w.task && t.project_id == project.id && t.draft.is_none()) {
                return Err("a tarefa escolhida para esperar não existe mais".into());
            }
            task.after = Some(w);
        }
        st.tasks.push(task.clone());
        app.save(&st)?;
        return Ok(task);
    }
    make_task(&app, &input)
}

/// A task that starts now: its branch, worktree and port are made here.
fn make_task(app: &App, input: &NewTask) -> CmdResult<Task> {
    let (snapshot, project) = {
        let st = app.state.lock().unwrap();
        let p = st.projects.iter().find(|p| p.id == input.project_id).cloned().ok_or("projeto não encontrado")?;
        (st.clone(), p)
    };
    let mut task = tasks::create_task(&snapshot, &project, input).map_err(err)?;
    let mut st = app.state.lock().unwrap();
    // Another task may have taken the same port while git was working.
    if st.tasks.iter().any(|t| t.port != 0 && t.port == task.port) {
        task.port = tasks::allocate_port(&st);
    }
    st.tasks.push(task.clone());
    app.save(&st)?;
    Ok(task)
}

/// Edits a backlog card that has not started.
#[tauri::command]
async fn task_update_draft(app: State<'_, App>, task_id: String, title: String, prompt: String, agent: Agent) -> CmdResult<Task> {
    // Starting works on a copy of the card: an edit now would be lost when it lands.
    if app.starting.lock().unwrap().contains(&task_id) {
        return Err("essa tarefa já está começando".into());
    }
    let mut st = app.state.lock().unwrap();
    let t = st.tasks.iter_mut().find(|t| t.id == task_id).ok_or("tarefa não encontrada")?;
    if t.draft.is_none() {
        return Err("essa tarefa já começou".into());
    }
    let prompt = prompt.trim().to_string();
    let title = title.trim();
    t.title = if title.is_empty() { tasks::title_from_prompt(&prompt) } else { title.chars().take(120).collect() };
    t.prompt = prompt;
    t.agent = agent;
    let task = t.clone();
    app.save(&st)?;
    Ok(task)
}

/// Starts a backlog card: makes its branch, worktree and port, and moves it to the working
/// column. `branch` None: the choice saved with the card.
#[tauri::command]
async fn task_start(
    handle: AppHandle,
    app: State<'_, App>,
    task_id: String,
    branch: Option<String>,
    existing_branch: bool,
    install_deps: bool,
    in_project: Option<bool>,
) -> CmdResult<Task> {
    if !app.starting.lock().unwrap().insert(task_id.clone()) {
        return Err("essa tarefa já está começando".into());
    }
    let result = start_draft(&app, &task_id, branch, existing_branch, install_deps, in_project.unwrap_or(false));
    app.starting.lock().unwrap().remove(&task_id);
    let task = result?;
    let _ = handle.emit("task-column", ColumnEvent::of(&task));
    Ok(task)
}

fn start_draft(app: &App, task_id: &str, branch: Option<String>, existing_branch: bool, install_deps: bool, in_project: bool) -> CmdResult<Task> {
    // Git runs on a copy, without holding the lock (like create_task).
    let (snapshot, project, card) = {
        let st = app.state.lock().unwrap();
        let card = st.tasks.iter().find(|t| t.id == task_id).cloned().ok_or("tarefa não encontrada")?;
        let project = st.projects.iter().find(|p| p.id == card.project_id).cloned().ok_or("projeto não encontrado")?;
        (st.clone(), project, card)
    };
    let saved = card.draft.clone().ok_or("essa tarefa já começou")?;
    let (branch, existing_branch) = match branch {
        Some(b) => (Some(b), existing_branch),
        None => (saved.branch, saved.existing_branch),
    };
    let input = NewTask {
        project_id: project.id.clone(),
        prompt: card.prompt.clone(),
        agent: card.agent,
        branch,
        existing_branch,
        install_deps,
        draft: false,
        in_project,
        after: None,
    };
    let base = if project.git { git::commit_of(&project.location, &project.base_branch) } else { None };
    let mut task = tasks::start_draft(&snapshot, &project, &card, &input).map_err(err)?;
    let mut st = app.state.lock().unwrap();
    // In a plan: where the base branch was, to tell later when this task's work arrives.
    if let (Some(base), Some(t)) = (base, st.plans.iter_mut().flat_map(|p| p.tasks.iter_mut()).find(|t| t.task_id.as_deref() == Some(task_id))) {
        t.base = base;
    }
    task.column = st
        .projects
        .iter()
        .find(|p| p.id == task.project_id)
        .map(|p| board::start_column(&p.board))
        .unwrap_or(task.column);
    // Another task may have taken the same port while git was working.
    if st.tasks.iter().any(|t| t.id != task_id && t.port != 0 && t.port == task.port) {
        task.port = tasks::allocate_port(&st);
    }
    let Some(slot) = st.tasks.iter_mut().find(|t| t.id == task_id) else {
        // Deleted while git was working: take the new worktree away again.
        drop(st);
        let _ = tasks::remove_task(&project, &task);
        return Err("tarefa não encontrada".into());
    };
    *slot = task.clone();
    app.save(&st)?;
    Ok(task)
}

/// The user dragged a card to another column.
#[tauri::command]
async fn task_move(handle: AppHandle, app: State<'_, App>, task_id: String, column_id: String) -> CmdResult<Task> {
    let task = {
        let mut st = app.state.lock().unwrap();
        board::move_task(&mut st, &task_id, &column_id, now_secs()).map_err(err)?;
        app.save(&st)?;
        st.tasks.iter().find(|t| t.id == task_id).cloned().ok_or("tarefa não encontrada")?
    };
    let _ = handle.emit("task-column", ColumnEvent::of(&task));
    Ok(task)
}

/// Replaces a project's columns. Cards of a removed column move (each gets a `task-column`).
#[tauri::command]
async fn board_set_columns(handle: AppHandle, app: State<'_, App>, project_id: String, columns: Vec<Column>) -> CmdResult<Project> {
    let (project, moved) = {
        let mut st = app.state.lock().unwrap();
        let before: HashMap<String, String> =
            st.tasks.iter().filter(|t| t.project_id == project_id).map(|t| (t.id.clone(), t.column.clone())).collect();
        board::set_columns(&mut st, &project_id, columns, now_secs()).map_err(err)?;
        app.save(&st)?;
        let moved: Vec<ColumnEvent> =
            st.tasks.iter().filter(|t| before.get(&t.id).is_some_and(|c| *c != t.column)).map(ColumnEvent::of).collect();
        (st.projects.iter().find(|p| p.id == project_id).cloned().ok_or("projeto não encontrado")?, moved)
    };
    for ev in moved {
        let _ = handle.emit("task-column", ev);
    }
    Ok(project)
}

/// Looks up the pull requests of a project's started tasks, in the background, one `gh` at a
/// time. Answers come as `task-pr` events, only for what changed.
#[tauri::command]
async fn task_pr_status(handle: AppHandle, app: State<'_, App>, project_id: String) -> CmdResult<()> {
    let now = now_secs();
    let ids: Vec<String> = {
        let st = app.state.lock().unwrap();
        st.projects.iter().find(|p| p.id == project_id).ok_or("projeto não encontrado")?;
        let q = app.pr.lock().unwrap();
        st.tasks
            .iter()
            .filter(|t| t.project_id == project_id && t.draft.is_none() && !t.branch.is_empty())
            .filter(|t| {
                let fresh = match &t.pr {
                    Some(pr) => {
                        let ttl = if matches!(pr.state, PrState::Merged | PrState::Closed) { 6 * 3600 } else { 600 };
                        now.saturating_sub(pr.checked_at) < ttl
                    }
                    None => false,
                };
                // Asked a moment ago without an answer (`gh` failed, no network), or none found.
                let tried = q.none_found.get(&t.id).is_some_and(|at| now.saturating_sub(*at) < 600);
                !fresh && !tried
            })
            .map(|t| t.id.clone())
            .collect()
    };
    let mut q = app.pr.lock().unwrap();
    for id in ids {
        if !q.queue.contains(&id) {
            q.queue.push_back(id);
        }
    }
    if q.running || q.queue.is_empty() {
        return Ok(());
    }
    q.running = true;
    drop(q);
    let h = handle.clone();
    std::thread::spawn(move || pr_worker(h));
    Ok(())
}

fn side_key(loc: &Location) -> String {
    match loc {
        Location::Windows { .. } => "windows".into(),
        Location::Wsl { distro, .. } => format!("wsl:{distro}"),
        Location::Local { .. } => "local".into(),
    }
}

/// Drains the pull request queue, then exits.
fn pr_worker(handle: AppHandle) {
    let app = handle.state::<App>();
    // Branches on origin, read once per project for this batch.
    let mut pushed: HashMap<String, HashSet<String>> = HashMap::new();
    // Repositories on Azure DevOps, also read once per batch.
    let mut on_azure: HashMap<String, Option<raya_core::azure::Repo>> = HashMap::new();
    loop {
        let id = {
            let mut q = app.pr.lock().unwrap();
            match q.queue.pop_front() {
                Some(id) => id,
                None => {
                    q.running = false;
                    return;
                }
            }
        };
        let Ok((project, task)) = app.started_task(&id) else { continue };
        // A task right in the project folder shares the folder's branch, which may change under it.
        let multi = tasks::multi_task(&project, &task);
        if (!project.git && !multi) || task.branch.is_empty() || task.in_project {
            continue;
        }
        // The checkouts to ask: the project's, or each repository's of a folder that groups several.
        let sides: Vec<(Location, Location)> = if multi {
            tasks::task_repos(&project, &task).into_iter().map(|r| (r.main, r.wt)).collect()
        } else {
            vec![(project.location.clone(), task_location(&project, &task))]
        };
        // A pull request seen before is asked about again even after its branch left GitHub (a
        // merge that deletes the branch, then a fetch that prunes it): otherwise the card would
        // say "open" for good and the cards waiting for this one would never start.
        let known = task.pr.as_ref().is_some_and(|p| matches!(p.state, PrState::Open | PrState::Draft));
        let on_github: Vec<(Location, Location)> = sides
            .iter()
            .filter(|(main, _)| {
                pushed
                    .entry(format!("{main:?}"))
                    .or_insert_with(|| git::pushed_branches(main).into_iter().collect())
                    .contains(&task.branch)
            })
            .cloned()
            .collect();
        // `pruned`: the branch is on GitHub nowhere anymore, so every repository is asked.
        let pruned = on_github.is_empty() && known;
        let sides = if pruned { sides } else { on_github };
        if sides.is_empty() {
            continue;
        }
        for (main, _) in &sides {
            on_azure.entry(format!("{main:?}")).or_insert_with(|| raya_core::azure::origin(main));
        }
        let azure_of = |main: &Location| on_azure.get(&format!("{main:?}")).and_then(|a| a.as_ref());
        // Signed in to GitHub on this side? Asked once per half hour; no means no PR info.
        let side = side_key(&project.location);
        let gh_ready = sides.iter().any(|(main, _)| azure_of(main).is_none()) && {
            let cached = app.pr.lock().unwrap().gh_auth.get(&side).filter(|(_, at)| at.elapsed() < Duration::from_secs(1800)).map(|(ok, _)| *ok);
            cached.unwrap_or_else(|| {
                let ok = git::gh_ready(&project.location);
                app.pr.lock().unwrap().gh_auth.insert(side.clone(), (ok, Instant::now()));
                ok
            })
        };
        // The same for `az`: missing or not signed in, it is left alone for ten minutes (each
        // call starts a whole program).
        let not_asked = std::cell::Cell::new(false);
        let ask_az = |repo: &raya_core::azure::Repo, wt: &Location, now: u64| -> Option<Option<PrInfo>> {
            let key = format!("{side} {}", repo.organization()?);
            if app.pr.lock().unwrap().az_off.get(&key).is_some_and(|at| at.elapsed() < Duration::from_secs(600)) {
                not_asked.set(true);
                return None;
            }
            match repo.newest(wt, &task.branch, now) {
                Ok(answer) => Some(answer),
                Err(e) => {
                    if raya_core::azure::not_ready(&e) {
                        app.pr.lock().unwrap().az_off.insert(key, Instant::now());
                        not_asked.set(true);
                    }
                    None
                }
            }
        };
        if !gh_ready && !sides.iter().any(|(main, _)| azure_of(main).is_some()) {
            continue;
        }
        let now = now_secs();
        // A failed lookup is not asked again for a while either. Several repositories: the
        // card shows an open one first, then a draft, then merged (all of them merged), then closed.
        let found: Option<Option<PrInfo>> = {
            let mut prs: Vec<PrInfo> = Vec::new();
            let mut failed = false;
            for (main, wt) in &sides {
                let answer = match azure_of(main) {
                    Some(repo) => ask_az(repo, wt, now),
                    None if gh_ready => git::pr_json(wt, &task.branch).ok().and_then(|json| board::parse_pr_json(&json, now).ok()),
                    None => None,
                };
                match answer {
                    Some(Some(pr)) => prs.push(pr),
                    Some(None) => {}
                    None => failed = true,
                }
            }
            // A lookup that failed says nothing: with any of them missing, only an open or
            // draft pull request found in another repository is news (the rest waits for a
            // full answer, so one failure cannot clear the card's badge).
            if failed && !prs.iter().any(|p| matches!(p.state, PrState::Open | PrState::Draft)) {
                None
            } else {
                let rank = |s: PrState| match s {
                    PrState::Open => 0,
                    PrState::Draft => 1,
                    PrState::Closed => 3,
                    PrState::Merged => 2,
                };
                // Merged only once every repository with the branch on GitHub has its PR merged.
                // (After a prune nobody knows which repositories had the branch: the pull requests
                // found speak for all.)
                let all_merged = !prs.is_empty() && (pruned || prs.len() == sides.len()) && prs.iter().all(|p| p.state == PrState::Merged);
                prs.sort_by_key(|p| rank(p.state));
                let first = prs.into_iter().find(|p| all_merged || p.state != PrState::Merged);
                Some(first)
            }
        };
        let Some(pr) = found else {
            // Not asked is not an answer: the card is looked up as soon as `az` may be asked.
            if !not_asked.get() {
                app.pr.lock().unwrap().none_found.insert(id.clone(), now);
            }
            continue;
        };
        if pr.is_none() {
            app.pr.lock().unwrap().none_found.insert(id.clone(), now);
        }
        let changed = {
            let mut st = app.state.lock().unwrap();
            let Some(t) = st.tasks.iter_mut().find(|t| t.id == id) else { continue };
            let same = match (&t.pr, &pr) {
                (Some(a), Some(b)) => a.number == b.number && a.state == b.state && a.url == b.url,
                (None, None) => true,
                _ => false,
            };
            if same {
                // Only the time of the check: kept in memory, saved with the next change.
                if let Some(a) = &mut t.pr {
                    a.checked_at = now;
                }
                false
            } else {
                t.pr = pr.clone();
                let _ = app.save(&st);
                true
            }
        };
        if changed {
            let _ = handle.emit("task-pr", PrEvent { task_id: id, pr });
        }
    }
}

/// Takes Raya's status hooks out of Gemini CLI's settings and deletes its OpenCode plugin and GitHub Copilot hooks file,
/// on this machine and in every WSL distro a project uses.
#[tauri::command]
async fn agent_hooks_remove(app: State<'_, App>) -> CmdResult<()> {
    let distros = project_distros(&app);
    let errors: Vec<String> =
        hooks::known_locations(&distros).iter().filter_map(|loc| hooks::remove(loc).err().map(|e| e.to_string())).collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("\n"))
    }
}

fn project_distros(app: &App) -> Vec<String> {
    let st = app.state.lock().unwrap();
    let mut d: Vec<String> = st
        .projects
        .iter()
        .filter_map(|p| match &p.location {
            Location::Wsl { distro, .. } => Some(distro.clone()),
            Location::Windows { .. } | Location::Local { .. } => None,
        })
        .collect();
    d.sort();
    d.dedup();
    d
}

#[tauri::command]
async fn delete_task(app: State<'_, App>, task_id: String) -> CmdResult<()> {
    if app.starting.lock().unwrap().contains(&task_id) {
        return Err("essa tarefa está começando; tente de novo em instantes".into());
    }
    let (project, task) = app.project_and_task(&task_id)?;
    app.watched.lock().unwrap().remove(&task_id);
    // Merged and deleted right after: what it delivered is noted while its branch is there.
    deals::note_arrived(&app, &project);
    tasks::remove_task(&project, &task).map_err(err)?;
    let leads: Vec<String> = {
        let mut st = app.state.lock().unwrap();
        st.tasks.retain(|t| t.id != task_id);
        let leads = st.links.iter().filter(|l| l.to == task_id).map(|l| l.from.clone()).collect();
        st.links.retain(|l| l.from != task_id && l.to != task_id);
        raya_core::plan::forget_task(&mut st, &task_id);
        raya_core::deals::forget_task(&mut st);
        app.save(&st)?;
        bus::prune(&app, &st);
        leads
    };
    if let Some(h) = app.handle.lock().unwrap().as_ref() {
        plans::emit(h);
        deals::emit(h);
    }
    for lead in leads {
        bus::notify_lead(&app, &lead);
    }
    Ok(())
}

// ---------- Agent links ----------

#[tauri::command]
async fn link_create(handle: AppHandle, app: State<'_, App>, from: String, to: String) -> CmdResult<bus::LinksPayload> {
    {
        let mut st = app.state.lock().unwrap();
        let agent = |id: &str| st.tasks.iter().find(|t| t.id == id).map(|t| t.agent);
        let (Some(a), Some(b)) = (agent(&from), agent(&to)) else { return Err("tarefa não encontrada".into()) };
        if st.tasks.iter().any(|t| (t.id == from || t.id == to) && t.draft.is_some()) {
            return Err(NOT_STARTED.into());
        }
        if from == to {
            return Err("um agente não pode se ligar a ele mesmo".into());
        }
        if b == Agent::Shell {
            return Err("um terminal sem agente não responde mensagens; ligue a um agente".into());
        }
        let _ = a;
        if st.links.iter().any(|l| l.from == from && l.to == to) {
            return Err("esses dois já estão ligados".into());
        }
        st.links.push(Link { id: uuid::Uuid::new_v4().to_string(), from: from.clone(), to });
        app.save(&st)?;
    }
    bus::notify_lead(&app, &from);
    bus::emit_links(&handle);
    Ok(bus::payload(&app))
}

#[tauri::command]
async fn link_remove(handle: AppHandle, app: State<'_, App>, id: String) -> CmdResult<()> {
    let lead = {
        let mut st = app.state.lock().unwrap();
        let lead = st.links.iter().find(|l| l.id == id).map(|l| l.from.clone());
        st.links.retain(|l| l.id != id);
        app.save(&st)?;
        bus::prune(&app, &st);
        lead
    };
    if let Some(lead) = lead {
        bus::notify_lead(&app, &lead);
    }
    bus::emit_links(&handle);
    Ok(())
}

#[tauri::command]
async fn links_pause(app: State<'_, App>, paused: bool) -> CmdResult<()> {
    let mut st = app.state.lock().unwrap();
    st.links_paused = paused;
    app.save(&st)
}

#[tauri::command]
async fn link_log(app: State<'_, App>, id: String) -> CmdResult<Vec<bus::LogEntry>> {
    Ok(bus::log(&app, &id))
}

fn spawn_terminal(
    handle: &AppHandle,
    app: &App,
    term_id: &str,
    launch: Launch,
    cols: u16,
    rows: u16,
    on_data: Channel<InvokeResponseBody>,
    task_id: Option<String>,
    track_activity: bool,
) -> CmdResult<()> {
    let spec = SpawnSpec { program: launch.program, args: launch.args, cwd: launch.cwd, env: launch.env, cols, rows };
    let h = handle.clone();
    let hd = handle.clone();
    let id = term_id.to_string();
    let activity_id = if track_activity { task_id.clone() } else { None };
    if let Some(tid) = &activity_id {
        app.activity.lock().unwrap().insert(tid.clone(), Activity::new());
    }
    let spawned_for = activity_id.clone();
    if let Some(tid) = &task_id {
        app.agent_terms.lock().unwrap().insert(tid.clone(), term_id.to_string());
        app.screens.lock().unwrap().insert(tid.clone(), vt100::Parser::new(rows.max(2), cols.max(2), 0));
    }
    let screen_id = task_id.clone();
    let registered = task_id.clone();
    let exit_term = term_id.to_string();
    let data_term = term_id.to_string();
    app.pty
        .spawn(
            term_id,
            spec,
            move |bytes| {
                // An older terminal of the same task (still printing after a newer one opened)
                // must not write into the newer one's screen or count as its activity.
                let current = match activity_id.as_ref().or(screen_id.as_ref()) {
                    Some(tid) => hd.state::<App>().agent_terms.lock().unwrap().get(tid) == Some(&data_term),
                    None => false,
                };
                if let Some(tid) = activity_id.as_ref().filter(|_| current) {
                    let app = hd.state::<App>();
                    // Only while the terminal is alive: output flushed after the exit must not
                    // bring the entry back (the task would show "waiting" forever).
                    let mut map = app.activity.lock().unwrap();
                    if let Some(a) = map.get_mut(tid) {
                        let echo = a.plain
                            && a.input_at.is_some_and(|t| t.elapsed() < Duration::from_millis(200))
                            && a.submit_at.is_none_or(|s| Some(s) < a.input_at);
                        if !echo {
                            a.last_output = Instant::now();
                        }
                        if a.scan.feed(&bytes) && !a.plain {
                            a.bell = true;
                            a.bell_at = Some(Instant::now());
                        }
                    }
                    drop(map);
                }
                if let Some(tid) = screen_id.as_ref().filter(|_| current) {
                    if let Some(p) = hd.state::<App>().screens.lock().unwrap().get_mut(tid) {
                        p.process(&bytes);
                    }
                }
                let _ = on_data.send(InvokeResponseBody::Raw(bytes));
            },
            move |code| {
                let _ = h.emit("pty-exit", ExitEvent { id, code });
                if let Some(task_id) = task_id {
                    let state = h.state::<App>();
                    {
                        let mut terms = state.agent_terms.lock().unwrap();
                        // An older terminal of this task ending after a newer one opened: the
                        // newer one keeps its screen, its watch and its status.
                        if terms.get(&task_id) != Some(&exit_term) {
                            return;
                        }
                        terms.remove(&task_id);
                        state.screens.lock().unwrap().remove(&task_id);
                    }
                    state.watched.lock().unwrap().remove(&task_id);
                    state.activity.lock().unwrap().remove(&task_id);
                    state.statuses.lock().unwrap().insert(task_id.clone(), "idle".into());
                    let _ = h.emit("task-status", StatusEvent { task_id, status: "idle".into() });
                }
            },
        )
        .map_err(|e| {
            if let Some(tid) = &spawned_for {
                app.activity.lock().unwrap().remove(tid);
            }
            if let Some(tid) = &registered {
                app.agent_terms.lock().unwrap().remove(tid);
                app.screens.lock().unwrap().remove(tid);
            }
            err(e)
        })
}

#[tauri::command]
async fn open_task_terminal(
    handle: AppHandle,
    app: State<'_, App>,
    task_id: String,
    term_id: String,
    cols: u16,
    rows: u16,
    on_data: Channel<InvokeResponseBody>,
) -> CmdResult<()> {
    let (project, task) = app.started_task(&task_id)?;
    // On WSL a terminal opened "in" a folder that is gone starts in the home folder, and the
    // agent would work there (with the task's first message). Asked before anything starts.
    if matches!(project.location, Location::Wsl { .. }) && exec::folder_gone(&task_location(&project, &task)) {
        return Err(format!("a pasta desta tarefa não existe mais ({}). Apague a tarefa para tirá-la da lista", task.worktree).into());
    }
    // Tasks right in the project folder (and every task of a project without git) share it.
    let shared_folder = app
        .state
        .lock()
        .unwrap()
        .tasks
        .iter()
        .any(|t| t.id != task.id && t.draft.is_none() && t.project_id == task.project_id && t.agent == task.agent && t.worktree == task.worktree);
    bus::prepare(&app, &task, &project.location);
    // Gemini CLI, OpenCode and GitHub Copilot report their state through small hooks in the user's own
    // setup; they act only inside Raya's terminals. Put in when first needed.
    // The user can turn them off in the settings (which also takes them out).
    if app.state.lock().unwrap().settings.agent_hooks {
        // Every agent learns how to reach the agents linked to it (`raya`), so another
        // orchestrator's skill installed on the machine does not take the request instead.
        if task.agent != Agent::Shell {
            let _ = hooks::install_skill(&project.location);
        }
        match task.agent {
            Agent::Gemini => {
                let _ = hooks::install_gemini(&project.location);
            }
            Agent::Opencode => {
                let _ = hooks::install_opencode(&project.location);
            }
            Agent::Copilot => {
                let _ = hooks::install_copilot(&project.location);
            }
            Agent::Antigravity => {
                let _ = hooks::install_antigravity(&project.location);
            }
            _ => {}
        }
    }
    let launch = tasks::task_launch(&project, &task, task.started, shared_folder).map_err(err)?;
    // A plain terminal is followed by its activity too (someone may run an agent in it by hand).
    let by_activity = task.agent == Agent::Shell || !task.agent.has_hooks();
    spawn_terminal(&handle, &app, &term_id, launch, cols, rows, on_data, Some(task_id.clone()), by_activity)?;
    if let Some(a) = app.activity.lock().unwrap().get_mut(&task_id) {
        a.plain = task.agent == Agent::Shell;
        a.settle_bell = task.agent == Agent::Antigravity;
    }
    // Every agent may write its state to the status file (Claude Code always does).
    if task.agent != Agent::Shell {
        if let Ok(file) = tasks::status_file(&project.location, &task.id) {
            app.watched.lock().unwrap().insert(task_id.clone(), file);
        }
    }
    // "Started" (reopen resumes instead of sending the first message again) only once the
    // agent has stayed up for a while: a failed login or a tab closed at once does not count.
    if !task.started {
        let h = handle.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(30));
            let app = h.state::<App>();
            if !app.pty.is_open(&term_id) {
                return;
            }
            let mut st = app.state.lock().unwrap();
            if let Some(t) = st.tasks.iter_mut().find(|t| t.id == task_id) {
                t.started = true;
            }
            let _ = app.save(&st);
        });
    }
    Ok(())
}

#[tauri::command]
async fn open_shell(
    handle: AppHandle,
    app: State<'_, App>,
    project_id: String,
    task_id: Option<String>,
    term_id: String,
    cols: u16,
    rows: u16,
    on_data: Channel<InvokeResponseBody>,
) -> CmdResult<()> {
    let (location, folder, task) = {
        let st = app.state.lock().unwrap();
        let p = st.projects.iter().find(|p| p.id == project_id).ok_or("projeto não encontrado")?;
        let task = task_id.as_ref().and_then(|id| st.tasks.iter().find(|t| &t.id == id)).cloned();
        if task.as_ref().is_some_and(|t| t.draft.is_some()) {
            return Err(NOT_STARTED.into());
        }
        let folder = task.as_ref().map(|t| t.worktree.clone()).unwrap_or_else(|| p.location.path().to_string());
        (p.location.clone(), folder, task)
    };
    if matches!(location, Location::Wsl { .. }) && exec::folder_gone(&location.with_path(folder.clone())) {
        return Err(format!("esta pasta não existe mais ({folder})").into());
    }
    // The browser helper ($BROWSER) may not be there yet if no task terminal opened on this side.
    let _ = raya_core::links::prepare_open(&location);
    let launch = tasks::shell_launch(&location, &folder, task.as_ref());
    spawn_terminal(&handle, &app, &term_id, launch, cols, rows, on_data, None, false)
}

/// The branch checked out in the project folder now (for a task that works right there).
#[tauri::command]
async fn current_branch(app: State<'_, App>, project_id: String) -> CmdResult<String> {
    let loc = {
        let st = app.state.lock().unwrap();
        st.projects.iter().find(|p| p.id == project_id).map(|p| p.location.clone()).ok_or("projeto não encontrado")?
    };
    git::current_branch(&loc).map_err(err)
}

/// The official installer command of an agent, as it will run on the project's side.
#[tauri::command]
fn agent_install_command(app: State<'_, App>, project_id: String, agent: Agent) -> CmdResult<Option<String>> {
    let st = app.state.lock().unwrap();
    let p = st.projects.iter().find(|p| p.id == project_id).ok_or("projeto não encontrado")?;
    Ok(tasks::agent_installer(&p.location, agent).map(String::from))
}

/// Runs an agent's installer in a terminal on the project's side. The terminal ends with it.
#[tauri::command]
async fn agent_install(
    handle: AppHandle,
    app: State<'_, App>,
    project_id: String,
    agent: Agent,
    term_id: String,
    cols: u16,
    rows: u16,
    on_data: Channel<InvokeResponseBody>,
) -> CmdResult<()> {
    let loc = {
        let st = app.state.lock().unwrap();
        st.projects.iter().find(|p| p.id == project_id).map(|p| p.location.clone()).ok_or("projeto não encontrado")?
    };
    let launch = tasks::install_launch(&loc, agent).map_err(err)?;
    spawn_terminal(&handle, &app, &term_id, launch, cols, rows, on_data, None, false)
}

#[tauri::command]
async fn available_agents(app: State<'_, App>, project_id: String) -> CmdResult<Vec<Agent>> {
    let loc = {
        let st = app.state.lock().unwrap();
        st.projects.iter().find(|p| p.id == project_id).map(|p| p.location.clone()).ok_or("projeto não encontrado")?
    };
    Ok(tasks::available_agents(&loc))
}

#[tauri::command]
fn pty_write(app: State<'_, App>, id: String, data: String) -> CmdResult<()> {
    let task = app.agent_terms.lock().unwrap().iter().find(|(_, t)| **t == id).map(|(k, _)| k.clone());
    if let Some(task) = task {
        // Typed by the user (escape sequences are arrow keys, mouse and the terminal's own
        // replies, like focus reports: those must not count as the user stepping in): the
        // status watcher tells an answered agent from a quiet one with this, and the lead's
        // message budget starts over.
        if !data.starts_with('\x1b') {
            bus::user_typed(&app, &task);
            if let Some(a) = app.activity.lock().unwrap().get_mut(&task) {
                let now = Instant::now();
                a.input_at = Some(now);
                if data.contains('\r') || data.contains('\n') {
                    a.submit_at = Some(now);
                }
            }
        }
    }
    app.pty.write(&id, data.as_bytes()).map_err(err)
}

/// How much of the Claude plan's session and weekly limits is used, from the last report a
/// Claude task's status line kept (WSL distros and Linux). None: off, or nothing reported yet.
#[tauri::command]
async fn claude_usage(app: State<'_, App>) -> CmdResult<Option<raya_core::usage::ClaudeUsage>> {
    let sides: Vec<Location> = {
        let st = app.state.lock().unwrap();
        if !st.settings.claude_usage {
            return Ok(None);
        }
        let mut seen = HashSet::new();
        st.projects
            .iter()
            .map(|p| p.location.clone())
            .filter(|l| !matches!(l, Location::Windows { .. }) && seen.insert(side_key(l)))
            .collect()
    };
    Ok(raya_core::usage::read(&sides))
}

#[derive(Serialize)]
struct GitRefresh {
    project: Project,
    tasks: Vec<Task>,
}

/// A project added as a plain folder that has since become a git repository with a commit
/// (`git init` by hand or by an agent): it turns into a git project, and its tasks, which work
/// in the folder itself, follow the branch checked out there. None: nothing changed.
/// Cheap (one `git` call), and only asked for projects without git, on a few events.
#[tauri::command]
async fn project_refresh_git(app: State<'_, App>, project_id: String) -> CmdResult<Option<GitRefresh>> {
    let project = {
        let st = app.state.lock().unwrap();
        st.projects.iter().find(|p| p.id == project_id).cloned().ok_or("projeto não encontrado")?
    };
    if project.git {
        return Ok(None);
    }
    // A folder that groups repositories stays one, even if someone runs `git init` at its top:
    // its tasks are copies of the repositories inside, and would lose them.
    if project.is_multi() {
        return Ok(refresh_repos(&app, &project)?.map(|project| GitRefresh { project, tasks: vec![] }));
    }
    let Ok(info) = git::repo_info(&project.location) else { return Ok(refresh_repos(&app, &project)?.map(|project| GitRefresh { project, tasks: vec![] })) };
    // The repository must be the folder itself, not a parent of it.
    let norm = |p: &str| p.trim_end_matches(['/', '\\']).replace('\\', "/").to_lowercase();
    if norm(&info.toplevel) != norm(project.location.path()) || !git::has_commits(&project.location) || info.branch == "HEAD" {
        return Ok(refresh_repos(&app, &project)?.map(|project| GitRefresh { project, tasks: vec![] }));
    }
    let mut st = app.state.lock().unwrap();
    let Some(p) = st.projects.iter_mut().find(|p| p.id == project_id) else { return Ok(None) };
    p.git = true;
    p.base_branch = info.branch.clone();
    let project = p.clone();
    let path = project.location.path().to_string();
    let mut changed = Vec::new();
    for t in st.tasks.iter_mut().filter(|t| t.project_id == project_id && t.draft.is_none() && t.worktree == path) {
        t.in_project = true;
        t.branch = info.branch.clone();
        changed.push(t.clone());
    }
    app.save(&st)?;
    Ok(Some(GitRefresh { project, tasks: changed }))
}

/// A folder without git of its own: which repositories it holds one level down, looked at
/// again at most every 20 s per project. A repository found before keeps the branch its tasks
/// start from. Some: the list changed.
fn refresh_repos(app: &App, project: &Project) -> Result<Option<Project>, String> {
    static LAST: OnceLock<Mutex<HashMap<String, Instant>>> = OnceLock::new();
    {
        let mut last = LAST.get_or_init(Default::default).lock().unwrap();
        if last.get(&project.id).is_some_and(|at| at.elapsed() < Duration::from_secs(20)) {
            return Ok(None);
        }
        last.insert(project.id.clone(), Instant::now());
    }
    // Could not look (WSL starting up…): keep what is known.
    let Some(found) = git::sub_repos(&project.location) else { return Ok(None) };
    let mut next: Vec<raya_core::SubRepo> = found.iter().map(|r| project.repo(&r.dir).cloned().unwrap_or_else(|| r.clone())).collect();
    // A repository known before and not found now only for a moment (in the middle of a
    // rebase, on a tag) stays, with its base, while its folder still holds a repository.
    let missing: Vec<String> = project.repos.iter().filter(|r| !found.iter().any(|f| f.dir == r.dir)).map(|r| r.dir.clone()).collect();
    for dir in git::still_repos(&project.location, &missing) {
        if let Some(r) = project.repo(&dir) {
            next.push(r.clone());
        }
    }
    next.sort_by_key(|r| r.dir.to_lowercase());
    if next.len() > git::MAX_SUB_REPOS {
        return Ok(None);
    }
    if next == project.repos {
        return Ok(None);
    }
    let mut st = app.state.lock().unwrap();
    let Some(p) = st.projects.iter_mut().find(|p| p.id == project.id) else { return Ok(None) };
    p.repos = next;
    let project = p.clone();
    app.save(&st)?;
    Ok(Some(project))
}

/// Saves an image pasted into a terminal on the project's side and answers its path there, for
/// the terminal to type in: agents read an image from its path. The bytes come as the request's
/// body; the project and the file type in headers.
#[tauri::command]
async fn paste_image(app: State<'_, App>, request: tauri::ipc::Request<'_>) -> CmdResult<String> {
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else { return Err("imagem inválida".into()) };
    let header = |name: &str| request.headers().get(name).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    if bytes.is_empty() || bytes.len() > 25 * 1024 * 1024 {
        return Err("a imagem está vazia ou é grande demais (mais de 25 MB)".into());
    }
    let ext = match header("x-ext").as_str() {
        e @ ("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp") => e.to_string(),
        _ => "png".to_string(),
    };
    let project_id = header("x-project");
    let loc = {
        let st = app.state.lock().unwrap();
        st.projects.iter().find(|p| p.id == project_id).map(|p| p.location.clone()).ok_or("projeto não encontrado")?
    };
    let (inside, host) = tasks::paste_file(&loc, &ext, header("x-keep") == "1").map_err(err)?;
    std::fs::write(&host, bytes).map_err(|e| format!("não deu para salvar a imagem: {e}"))?;
    Ok(inside)
}

/// The app's data folder (where crash.log is kept).
struct DataDir(std::path::PathBuf);

/// The last internal error, once, if one happened since the window last asked.
#[tauri::command]
fn crash_report(dir: State<'_, DataDir>) -> Option<String> {
    crash::take_new(&dir.0)
}

/// Opens an http(s) address in the default browser (links clicked in a terminal).
#[tauri::command]
fn open_url(url: String) -> CmdResult<()> {
    let web = url.starts_with("http://") || url.starts_with("https://");
    if !web || url.chars().any(|c| c.is_control() || c == '"') {
        return Err("endereço inválido".into());
    }
    open_in_browser(&url)
}

/// The system opens it itself: `explorer.exe` shows a folder instead when the address has a "?".
#[cfg(windows)]
fn open_in_browser(url: &str) -> CmdResult<()> {
    use windows_sys::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (verb, target) = (wide("open"), wide(url));
    let none = std::ptr::null();
    let done = unsafe { ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), target.as_ptr(), none, none, SW_SHOWNORMAL) };
    // Above 32 it worked (that is how this old call answers).
    if done as usize > 32 {
        Ok(())
    } else {
        Err("não deu para abrir o navegador".into())
    }
}

#[cfg(not(windows))]
fn open_in_browser(url: &str) -> CmdResult<()> {
    raya_core::open::url(url).map_err(err)
}

#[cfg(test)]
mod browser_tests {
    /// Opens a tab for real: RAYA_OPEN_URL=http://127.0.0.1:port/... cargo test -- --ignored opens_url_for_real
    #[test]
    #[ignore]
    fn opens_url_for_real() {
        super::open_in_browser(&std::env::var("RAYA_OPEN_URL").unwrap()).unwrap();
    }
}

#[tauri::command]
fn pty_resize(app: State<'_, App>, id: String, cols: u16, rows: u16) -> CmdResult<()> {
    let task = app.agent_terms.lock().unwrap().iter().find(|(_, t)| **t == id).map(|(k, _)| k.clone());
    if let Some(task) = task {
        if let Some(p) = app.screens.lock().unwrap().get_mut(&task) {
            p.set_size(rows.max(2), cols.max(2));
        }
    }
    app.pty.resize(&id, cols, rows).map_err(err)
}

/// The window has shown this much more of a terminal's output: reading it goes on.
#[tauri::command]
fn pty_shown(app: State<'_, App>, id: String, bytes: usize) {
    app.pty.shown(&id, bytes);
}

#[tauri::command]
fn pty_kill(app: State<'_, App>, id: String) -> CmdResult<()> {
    app.pty.kill(&id).map_err(err)
}

fn task_location(project: &Project, task: &Task) -> Location {
    project.location.with_path(task.worktree.clone())
}

/// A look at git can wait for a slow repository or for WSL to start: on a thread for that, so
/// the commands that share Tauri's few threads (typing in a terminal) go on.
async fn aside<T: Send + 'static>(handle: AppHandle, look: impl FnOnce(&App) -> CmdResult<T> + Send + 'static) -> CmdResult<T> {
    tauri::async_runtime::spawn_blocking(move || look(&handle.state::<App>())).await.map_err(err)?
}

/// The changes panel's list.
#[derive(Serialize, Default)]
struct Changes {
    files: Vec<FileChange>,
    /// Some of the task's repositories could not be read: which, and why.
    failed: Option<String>,
}

#[tauri::command]
async fn task_changes(handle: AppHandle, task_id: String) -> CmdResult<Changes> {
    aside(handle, move |app| {
        let (project, task) = app.started_task(&task_id)?;
        // The panel turned to this task: what it was still reading for another is let go.
        let cancel = app.changes_turn.to(&task_id);
        if tasks::multi_task(&project, &task) {
            // Each repository's changes against its own base, marked with its folder.
            let look = git::changes_many(&project.location, &task_checkouts(&project, &task), &cancel).map_err(err)?;
            let failed = look.failed.iter().map(|(dir, why)| format!("{dir}: {why}")).collect::<Vec<_>>().join("; ");
            return Ok(Changes { files: look.files, failed: Some(failed).filter(|f| !f.is_empty()) });
        }
        if !project.git {
            return Ok(Changes::default());
        }
        let files = git::changes(&task_location(&project, &task), &project.base_branch, &cancel).map_err(err)?;
        Ok(Changes { files, failed: None })
    })
    .await
}

/// A task's checkout in each repository: (repository folder, checkout path, base branch).
fn task_checkouts(project: &Project, task: &Task) -> Vec<(String, String, String)> {
    tasks::task_repos(project, task).into_iter().map(|r| (r.dir, r.wt.path().to_string(), r.base)).collect()
}

#[tauri::command]
async fn task_diff(handle: AppHandle, task_id: String) -> CmdResult<String> {
    aside(handle, move |app| {
        let (project, task) = app.started_task(&task_id)?;
        let cancel = app.diff_turn.to(&task_id);
        if tasks::multi_task(&project, &task) {
            // One diff for all, each path under its repository's folder.
            return git::diff_many(&project.location, &task_checkouts(&project, &task), &cancel).map_err(err);
        }
        if !project.git {
            return Ok(String::new());
        }
        git::diff(&task_location(&project, &task), &project.base_branch, &cancel).map_err(err)
    })
    .await
}

/// A new file of the task (git does not track it yet), as a diff that adds all of it.
#[tauri::command]
async fn task_new_file(app: State<'_, App>, task_id: String, path: String, repo: Option<String>) -> CmdResult<String> {
    let (project, task) = app.started_task(&task_id)?;
    // Only a file inside the task's folder, as the panel lists them.
    if !std::path::Path::new(&path).components().all(|c| matches!(c, std::path::Component::Normal(_))) {
        return Err("arquivo inválido".into());
    }
    let wt = match &repo {
        Some(dir) => tasks::task_repos(&project, &task).into_iter().find(|r| &r.dir == dir).ok_or("repositório não encontrado")?.wt,
        None => task_location(&project, &task),
    };
    let file = std::path::Path::new(&tasks::host_view(&wt, wt.path())).join(&path);
    let shown = repo.map_or(path.clone(), |dir| format!("{dir}/{path}"));
    git::new_file_diff(&file, &shown).map_err(err)
}

#[derive(Serialize, Default)]
struct BaseStatus {
    /// Commits the base branch has that the task's branch does not (only tasks behind).
    behind: HashMap<String, u32>,
    /// Backlog cards whose awaited task reached the base: the window starts them.
    ready: Vec<String>,
    /// Working tasks whose agent was just told the awaited task arrived.
    told: Vec<String>,
    /// Cards that stopped waiting because the awaited task was deleted.
    stopped: Vec<String>,
}

/// Where each task stands against the project's base branch, and what waiting tasks do now
/// that the task they wait for may have arrived. Asked on focus and when an agent stops, never
/// on a timer.
#[tauri::command]
async fn base_status(handle: AppHandle, project_id: String) -> CmdResult<BaseStatus> {
    aside(handle, move |app| base_status_now(app, &project_id)).await
}

fn base_status_now(app: &App, project_id: &str) -> CmdResult<BaseStatus> {
    let (project, list) = {
        let st = app.state.lock().unwrap();
        let p = st.projects.iter().find(|p| p.id == project_id).cloned().ok_or("projeto não encontrado")?;
        let list: Vec<Task> = st.tasks.iter().filter(|t| t.project_id == p.id).cloned().collect();
        (p, list)
    };
    if !project.git {
        return Ok(BaseStatus { behind: multi_behind(&project, &list), ..Default::default() });
    }
    if !project.git || project.base_branch.is_empty() {
        return Ok(BaseStatus::default());
    }
    let (repo, base) = (&project.location, project.base_branch.as_str());
    let own = |t: &Task| t.draft.is_none() && !t.in_project && !t.branch.is_empty() && t.branch != base;
    let branches: Vec<String> = list.iter().filter(|t| own(t)).map(|t| t.branch.clone()).collect();
    let compare = git::Compare { repo: repo.clone(), base: base.to_string(), branches };
    let counts = if compare.branches.is_empty() { git::Counts::new() } else { git::behind(&[compare]).remove(0) };
    // A branch with nothing of its own beyond the base (merged already, or no commits yet)
    // has nothing to bring in worth a notice.
    let behind = list
        .iter()
        .filter(|t| own(t))
        .filter_map(|t| counts.get(&t.branch).filter(|(ahead, n)| *ahead > 0 && *n > 0).map(|(_, n)| (t.id.clone(), *n)))
        .collect();

    let landed = plans::note_landed(app, &project, &list);
    deals::note_arrived(app, &project);
    deals::check(app, project_id);
    let in_plan: HashSet<String> = app.state.lock().unwrap().plans.iter().flat_map(|p| p.tasks.iter()).filter_map(|t| t.task_id.clone()).collect();
    // A plan's task may wait for more than one: once one arrives, it waits for the next.
    let next_wait = |t: &Task| plans::next_wait(&app.state.lock().unwrap(), t);

    let (mut ready, mut told, mut settled, mut stopped) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut moved_on: HashMap<String, String> = HashMap::new();
    for t in list.iter().filter(|t| t.after.is_some()) {
        let wait = t.after.as_ref().unwrap();
        let Some(pre) = list.iter().find(|p| p.id == wait.task) else {
            if let Some(next) = next_wait(t) {
                moved_on.insert(t.id.clone(), next);
                continue;
            }
            settled.push(t.id.clone()); // the awaited task was deleted: stop waiting
            stopped.push(t.id.clone());
            continue;
        };
        if !own(pre) {
            continue;
        }
        // Merged here (its commits are in the base now, and were not when the wait began), or
        // merged as a pull request (squash and rebase merges included) and the base has moved
        // since: the base the waiting task starts from has that work.
        let merged_here = git::is_ancestor(repo, &pre.branch, base) == Some(true) && git::is_ancestor(repo, &pre.branch, &wait.base) == Some(false);
        let merged_pr = pre.pr.as_ref().is_some_and(|p| p.state == PrState::Merged)
            && git::commit_of(repo, base).is_some_and(|now| now != wait.base);
        // A plan's task is judged from its own start: it may have started long after the wait
        // began, from a base that had already moved.
        let arrived = if in_plan.contains(&pre.id) { landed.contains(&pre.id) } else { merged_here || merged_pr };
        if !arrived {
            continue;
        }
        if t.draft.is_some() {
            if let Some(next) = next_wait(t) {
                moved_on.insert(t.id.clone(), next);
                continue;
            }
        }
        if t.draft.is_some() {
            // It starts now from the updated base: nothing left to tell it.
            ready.push(t.id.clone());
            settled.push(t.id.clone());
        } else {
            let text = format!("Raya: \"{}\" was merged into {base}. Run git merge {base}, fix any conflicts, then continue.", if pre.title.is_empty() { &pre.branch } else { &pre.title });
            bus::tell(&app, t, repo, &text, false);
            told.push(t.id.clone());
            settled.push(t.id.clone());
        }
    }
    if !settled.is_empty() || !moved_on.is_empty() {
        let mut st = app.state.lock().unwrap();
        for t in st.tasks.iter_mut().filter(|t| settled.contains(&t.id)) {
            t.after = None;
        }
        for t in st.tasks.iter_mut() {
            if let (Some(next), Some(wait)) = (moved_on.get(&t.id), t.after.as_mut()) {
                wait.task = next.clone();
            }
        }
        app.save(&st)?;
    }
    Ok(BaseStatus { behind, ready, told, stopped })
}

/// A project that groups repositories: for each task with a copy of its own, the commits its
/// repositories' bases have that it lacks, added up over the repositories where it has work of
/// its own.
fn multi_behind(project: &Project, list: &[Task]) -> HashMap<String, u32> {
    let own: Vec<&Task> = list.iter().filter(|t| t.draft.is_none() && !t.in_project && !t.repos.is_empty()).collect();
    let mut groups: Vec<(&str, &str)> = own.iter().flat_map(|t| t.repos.iter().map(|r| (r.dir.as_str(), r.base_branch.as_str()))).collect();
    groups.sort();
    groups.dedup();
    let mine = |dir: &str, base: &str| own.iter().filter(|t| t.repos.iter().any(|r| r.dir == dir && r.base_branch == base)).copied().collect::<Vec<_>>();
    let compare: Vec<git::Compare> = groups
        .iter()
        .map(|(dir, base)| git::Compare {
            repo: tasks::repo_location(project, dir),
            base: base.to_string(),
            branches: mine(dir, base).iter().map(|t| t.branch.clone()).collect(),
        })
        .collect();
    let mut behind: HashMap<String, u32> = HashMap::new();
    for (counts, (dir, base)) in git::behind(&compare).iter().zip(groups) {
        for t in mine(dir, base) {
            if let Some((_, n)) = counts.get(&t.branch).filter(|(ahead, n)| *ahead > 0 && *n > 0) {
                *behind.entry(t.id.clone()).or_default() += n;
            }
        }
    }
    behind
}

/// A new name for a task. Its branch and folder keep theirs.
#[tauri::command]
async fn task_rename(app: State<'_, App>, handle: AppHandle, task_id: String, title: String) -> CmdResult<Task> {
    let title: String = title.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect();
    let (task, leads) = {
        let mut st = app.state.lock().unwrap();
        let before = raya_core::links::handles(&st.tasks);
        let t = st.tasks.iter_mut().find(|t| t.id == task_id).ok_or("tarefa não encontrada")?;
        if !title.is_empty() {
            t.title = title;
        }
        let task = t.clone();
        app.save(&st)?;
        // Linked agents call each other by a name made from the title: tell the ones who
        // use a name that changed.
        let after = raya_core::links::handles(&st.tasks);
        let leads: HashSet<String> = st.links.iter().filter(|l| before.get(&l.to) != after.get(&l.to)).map(|l| l.from.clone()).collect();
        (task, leads)
    };
    for lead in &leads {
        bus::notify_lead(&app, lead);
    }
    bus::emit_links(&handle);
    Ok(task)
}

/// The language the window is in, for the text the backend writes itself (notifications).
#[tauri::command]
fn set_language(app: State<'_, App>, lang: String) {
    app.english.store(lang == "en", std::sync::atomic::Ordering::Relaxed);
    tasks::set_english(lang == "en");
}

/// Stops a card from waiting for another task.
#[tauri::command]
async fn task_stop_waiting(app: State<'_, App>, task_id: String) -> CmdResult<Task> {
    let mut st = app.state.lock().unwrap();
    let t = st.tasks.iter_mut().find(|t| t.id == task_id).ok_or("tarefa não encontrada")?;
    t.after = None;
    let task = t.clone();
    app.save(&st)?;
    Ok(task)
}

/// Brings the project's base branch into the task's own branch (in its worktree).
#[tauri::command]
async fn task_sync_base(app: State<'_, App>, task_id: String) -> CmdResult<git::SyncOutcome> {
    let (project, task) = app.started_task(&task_id)?;
    if task.in_project {
        return Err("esta tarefa trabalha direto na pasta do projeto".into());
    }
    if tasks::multi_task(&project, &task) {
        // Each repository brings its own base in; the worst outcome is the answer (a
        // repository that merged stays merged). An error names what already went in.
        let mut outcome = git::SyncOutcome::Merged;
        let mut merged: Vec<String> = Vec::new();
        for r in tasks::task_repos(&project, &task) {
            match git::merge_base_in(&r.wt, &r.base) {
                Ok(git::SyncOutcome::Merged) => merged.push(r.dir.clone()),
                Ok(git::SyncOutcome::Conflict) => outcome = git::SyncOutcome::Conflict,
                Ok(git::SyncOutcome::Dirty) if outcome == git::SyncOutcome::Merged => outcome = git::SyncOutcome::Dirty,
                Ok(_) => {}
                Err(e) => {
                    let before = if merged.is_empty() { String::new() } else { format!("A base já entrou em {}. ", merged.join(", ")) };
                    return Err(format!("{before}{}: {e}", r.dir));
                }
            }
        }
        return Ok(outcome);
    }
    git::merge_base_in(&task_location(&project, &task), &project.base_branch).map_err(err)
}

/// Asks the task's agent to bring the base branch in itself (it can resolve conflicts).
#[tauri::command]
async fn task_ask_sync(app: State<'_, App>, task_id: String) -> CmdResult<()> {
    let (project, task) = app.started_task(&task_id)?;
    // Nobody to ask: a terminal-only task has no agent, and a closed terminal would get the
    // request at some later opening, long after the button said "asked".
    if task.agent == Agent::Shell {
        return Err("esta tarefa não tem agente: use \"Trazer a base\"".into());
    }
    if !app.agent_terms.lock().unwrap().contains_key(&task_id) || bus::has_ended(&app, &task_id) {
        return Err("o terminal do agente está fechado: abra a tarefa e peça de novo".into());
    }
    let base = &project.base_branch;
    let text = if tasks::multi_task(&project, &task) {
        let each: Vec<String> = tasks::task_repos(&project, &task).iter().map(|r| format!("in {}/ run git merge {}", r.dir, r.base)).collect();
        format!("Raya: the base branches have new commits. {}; fix any conflicts, then continue.", each.join(", "))
    } else {
        format!("Raya: {base} has new commits. Run git merge {base}, fix any conflicts, then continue.")
    };
    bus::tell(&app, &task, &project.location, &text, true);
    Ok(())
}

#[tauri::command]
async fn task_merge(app: State<'_, App>, task_id: String) -> CmdResult<String> {
    let (project, task) = app.started_task(&task_id)?;
    if task.in_project {
        return Err("esta tarefa trabalha direto na pasta do projeto: as mudanças já estão lá".into());
    }
    if tasks::multi_task(&project, &task) {
        return merge_multi(&project, &task);
    }
    git::merge_into_base(&project.location, &task_location(&project, &task), &project.base_branch, &task.branch)
        .map_err(err)
}

/// Merges the task's branch into each repository's base, in the project's own checkouts. Only
/// repositories where the task has commits; everything is checked first, so a problem in one
/// stops the merge before any repository moves. Answers with the folders merged (one per line).
fn merge_multi(project: &Project, task: &Task) -> CmdResult<String> {
    // A repository that cannot be read (its base branch renamed or deleted, its copy gone)
    // stops everything with its name, instead of being left out of a merge that says it worked.
    let mut repos: Vec<tasks::TaskRepo> = Vec::new();
    for r in tasks::task_repos(project, task) {
        let ahead = git::ahead(&r.wt, &r.base).map_err(|e| format!("{}: não deu para comparar com a branch {} ({e})", r.dir, r.base))?;
        if ahead > 0 || git::is_dirty(&r.wt).map_err(|e| format!("{}: {e}", r.dir))? {
            repos.push(r);
        }
    }
    if repos.is_empty() {
        return Err("nenhum repositório tem commits desta tarefa ainda. Peça ao agente para fazer o commit e tente de novo".into());
    }
    for r in &repos {
        git::on_branch(&r.wt, &task.branch).map_err(|e| format!("{}: {e}", r.dir))?;
        if git::is_dirty(&r.wt).unwrap_or(false) {
            return Err(format!("{}: a tarefa tem mudanças sem commit. Peça ao agente para fazer o commit (ou faça você) e tente de novo", r.dir));
        }
        let current = git::current_branch(&r.main).unwrap_or_default();
        if current != r.base {
            return Err(format!("{}: a pasta principal está na branch {current}; troque para {} antes de juntar", r.dir, r.base));
        }
        if git::is_dirty(&r.main).unwrap_or(false) {
            return Err(format!("{}: a pasta principal tem mudanças sem commit; resolva antes de juntar", r.dir));
        }
    }
    let mut done: Vec<String> = Vec::new();
    for r in &repos {
        if let Err(e) = git::merge_into_base(&r.main, &r.wt, &r.base, &task.branch) {
            let before = if done.is_empty() { String::new() } else { format!("{} já foi juntado. ", done.join(", ")) };
            return Err(format!("{before}{}: {e}", r.dir));
        }
        done.push(r.dir.clone());
    }
    Ok(done.join("\n"))
}

/// Pushes a branch and opens its pull request, on GitHub with `gh` or on Azure DevOps with `az`.
/// Where `az` cannot, the answer is the page to create it, for the browser. Raya handles no login.
fn open_pull(app: &App, wt: &Location, branch: &str, base: &str, task: &Task) -> anyhow::Result<String> {
    let Some(repo) = raya_core::azure::origin(wt) else { return git::open_pr(wt, branch, base) };
    git::push(wt, branch)?;
    let url = repo.open_pr(wt, branch, base, if task.title.trim().is_empty() { branch } else { &task.title });
    if !url.contains("/pullrequestcreate?") {
        // `az` works now, whatever it said before: the card may ask it again.
        app.pr.lock().unwrap().az_off.remove(&format!("{} {}", side_key(wt), repo.organization().unwrap_or_default()));
    }
    Ok(url)
}

/// Pushes the task's branch and opens a pull request in each repository where it has commits.
/// Answers one line per repository: its folder, a tab, then what `gh` printed (the address).
fn pr_multi(app: &App, project: &Project, task: &Task) -> CmdResult<String> {
    let mut lines = Vec::new();
    for r in tasks::task_repos(project, task) {
        let branch = if task.in_project { git::current_branch(&r.wt).unwrap_or_default() } else { task.branch.clone() };
        if branch.is_empty() || branch == r.base {
            continue;
        }
        // Told with an error: what was opened before it. A page still to be filled in opens now,
        // since the answer that would carry it is lost.
        let said = |lines: &Vec<String>| {
            let (by_hand, opened): (Vec<_>, Vec<_>) = lines.iter().filter_map(|l| l.split_once('\t')).partition(|(_, url)| url.contains("/pullrequestcreate?"));
            for (_, url) in &by_hand {
                let _ = open_in_browser(url);
            }
            let names = |l: &[(&str, &str)]| l.iter().map(|(dir, _)| *dir).collect::<Vec<_>>().join(", ");
            let mut text = String::new();
            if !opened.is_empty() {
                text.push_str(&format!("PR aberto em {}. ", names(&opened)));
            }
            if !by_hand.is_empty() {
                text.push_str(&format!("Termine no navegador o PR de {}. ", names(&by_hand)));
            }
            text
        };
        let ahead = git::ahead(&r.wt, &r.base).map_err(|e| format!("{}{}: não deu para comparar com a branch {} ({e})", said(&lines), r.dir, r.base))?;
        if ahead == 0 {
            continue;
        }
        let out = match open_pull(app, &r.wt, &branch, &r.base, task) {
            Ok(out) => out,
            // Opened before (the repository had commits then, and has new ones now): the push
            // went through, and that pull request carries them.
            Err(e) if e.to_string().contains("already exists") => continue,
            Err(e) => return Err(format!("{}{}: {e}", said(&lines), r.dir)),
        };
        lines.push(format!("{}\t{}", r.dir, out.lines().last().unwrap_or("").trim()));
    }
    if lines.is_empty() {
        return Err("nenhum repositório tem commits novos desta tarefa para um pull request (os que têm já têm PR aberto)".into());
    }
    Ok(lines.join("\n"))
}

#[tauri::command]
async fn task_pr(app: State<'_, App>, task_id: String) -> CmdResult<String> {
    let (project, task) = app.started_task(&task_id)?;
    if tasks::multi_task(&project, &task) {
        let out = pr_multi(&app, &project, &task)?;
        app.pr.lock().unwrap().none_found.remove(&task_id);
        return Ok(out);
    }
    // Right in the project folder: the branch checked out there now.
    let branch = if task.in_project { git::current_branch(&project.location).map_err(err)? } else { task.branch.clone() };
    if branch == project.base_branch {
        return Err(format!("a pasta está na {branch}, a branch principal: não há pull request para abrir").into());
    }
    let out = open_pull(&app, &task_location(&project, &task), &branch, &project.base_branch, &task).map_err(err)?;
    // The card may show the new pull request at the next refresh, not ten minutes from now.
    app.pr.lock().unwrap().none_found.remove(&task_id);
    Ok(out)
}

#[tauri::command]
async fn open_vscode(app: State<'_, App>, task_id: String) -> CmdResult<()> {
    let (project, task) = app.started_task(&task_id)?;
    raya_core::open::vscode(&project.location, &task.worktree).map_err(err)
}

/// The task's folder in the system's file manager.
#[tauri::command]
async fn open_folder(app: State<'_, App>, task_id: String) -> CmdResult<()> {
    let (project, task) = app.started_task(&task_id)?;
    raya_core::open::file_manager(&project.location, &task.worktree).map_err(err)
}

// ---------- Updates ----------
// The check runs in Rust so the feed address can come from the user's settings.

#[derive(Default)]
struct PendingUpdate(Mutex<Option<tauri_plugin_updater::Update>>);

#[derive(Serialize)]
struct UpdateInfo {
    version: String,
    notes: String,
}

#[tauri::command]
async fn update_check(handle: AppHandle, pending: State<'_, PendingUpdate>) -> CmdResult<Option<UpdateInfo>> {
    if memory::packaged() {
        // The Microsoft Store updates this copy; the app's own updater must not touch it.
        return Ok(None);
    }
    // Always the address built into the app (https://useraya.io/updates/latest.json).
    let update = handle.updater_builder().build().map_err(err)?.check().await.map_err(err)?;
    let info = update.as_ref().map(|u| UpdateInfo { version: u.version.clone(), notes: u.body.clone().unwrap_or_default() });
    *pending.0.lock().unwrap() = update;
    Ok(info)
}

#[tauri::command]
async fn update_install(
    handle: AppHandle,
    pending: State<'_, PendingUpdate>,
    on_event: Channel<serde_json::Value>,
) -> CmdResult<()> {
    // Cloned, not taken: if the download fails, the Update button must still work.
    let update = pending.0.lock().unwrap().clone().ok_or("nenhuma atualização para instalar")?;
    let mut got: u64 = 0;
    let progress = on_event.clone();
    update
        .download_and_install(
            move |chunk, total| {
                got += chunk as u64;
                let _ = progress.send(serde_json::json!({ "got": got, "total": total }));
            },
            move || {
                let _ = on_event.send(serde_json::json!({ "finished": true }));
            },
        )
        .await
        .map_err(err)?;
    handle.restart();
}

#[tauri::command]
async fn port_open(port: u16) -> bool {
    tauri::async_runtime::spawn_blocking(move || raya_core::ports::port_open(port)).await.unwrap_or(false)
}

/// Dev-server ports listening on this machine and in the WSL distros the projects use.
#[tauri::command]
async fn listening_ports(app: State<'_, App>) -> CmdResult<Vec<u16>> {
    let distros = project_distros(&app);
    tauri::async_runtime::spawn_blocking(move || raya_core::ports::listening_ports(&distros)).await.map_err(err)
}

#[tauri::command]
async fn memory_mb() -> CmdResult<u64> {
    Ok(memory::app_memory_bytes() / (1024 * 1024))
}

/// Reads each running task's status file and tells the UI (and Windows) when it changes.
fn start_status_watcher(handle: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_millis(700));
        bus::tick(&handle);
        let app = handle.state::<App>();
        let mut updates: Vec<(String, String, bool)> = Vec::new();

        // Agents write their state to a file (Claude Code's and Gemini's hooks, OpenCode's
        // plugin, Codex's notify). Claude Code's file is the whole story; for the others a
        // new write is noted and weighed with the terminal activity below.
        let watched: Vec<(String, String)> =
            app.watched.lock().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        for (task_id, file) in watched {
            let Ok(meta) = std::fs::metadata(&file) else { continue };
            let mtime = meta.modified().ok();
            let seen = app.activity.lock().unwrap().get(&task_id).map(|a| a.file_status.is_some() && a.file_mtime == mtime);
            if seen == Some(true) {
                continue;
            }
            let Ok(raw) = std::fs::read_to_string(&file) else { continue };
            let status = raw.trim().to_string();
            if status.is_empty() {
                continue;
            }
            match app.activity.lock().unwrap().get_mut(&task_id) {
                Some(a) => {
                    a.file_status = Some(status);
                    a.file_mtime = mtime;
                    a.file_at = Instant::now();
                    // The agent's own report beats a bell from the same moment.
                    a.held = None;
                    a.bell = false;
                }
                None => updates.push((task_id, status, true)),
            }
        }

        // A bell means waiting for you. An agent that reports through its status file is
        // believed; after its report, only the user answering it (typing after "waiting",
        // Enter after "done") followed by output that keeps coming means it is working again:
        // a redraw or resumed scrollback does not. For an agent that never reported, output
        // flowing is a guess at "working" and quiet a guess at "waiting": good enough for the
        // status dot, but a guess never moves a card (`real` is false).
        {
            let mut activity = app.activity.lock().unwrap();
            let statuses = app.statuses.lock().unwrap();
            let settle = Duration::from_millis(1500);
            for (task_id, a) in activity.iter_mut() {
                let settling = a.settle_bell && a.bell_at.is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
                let (status, real) = if a.bell && !settling {
                    a.bell = false;
                    a.held = Some(Instant::now());
                    ("waiting".to_string(), true)
                } else if let Some(since) = a.held {
                    // Stay "waiting" until output arrives well after the bell.
                    if a.last_output > since + settle {
                        a.held = None;
                        if a.file_status.is_some() {
                            a.file_status = Some("working".into());
                            a.file_at = Instant::now();
                        }
                        ("working".to_string(), true)
                    } else {
                        continue;
                    }
                } else if let Some(reported) = a.file_status.clone() {
                    let answered = match reported.as_str() {
                        "waiting" => a.input_at.filter(|t| *t > a.file_at),
                        "done" => a.submit_at.filter(|t| *t > a.file_at),
                        _ => None,
                    };
                    match answered {
                        Some(at) if a.last_output > at + settle && a.last_output.elapsed() < QUIET_AFTER => {
                            // Stays "working" until the agent's next report.
                            a.file_status = Some("working".into());
                            a.file_at = Instant::now();
                            ("working".to_string(), true)
                        }
                        _ => (reported, true),
                    }
                } else if a.last_output.elapsed() < QUIET_AFTER {
                    ("working".to_string(), false)
                } else if statuses.get(task_id).map(String::as_str) == Some("working") {
                    // A plain terminal that went quiet is just idle, not asking anything.
                    (if a.plain { "idle" } else { "waiting" }.to_string(), false)
                } else {
                    continue;
                };
                updates.push((task_id.clone(), status, real));
            }
        }

        // An agent of a plan that never got to work is stopped at a question of its own (trust
        // this folder? sign in?) or is not installed: only its terminal says so, so it waits for
        // the user. Without this the plan would say "reading the code" forever.
        let mut unheard: Vec<String> = app.agent_terms.lock().unwrap().keys().cloned().collect();
        {
            let st = app.state.lock().unwrap();
            unheard.retain(|id| st.plans.iter().any(|p| p.unheard(id)));
        }
        for id in unheard {
            let reported = app.watched.lock().unwrap().get(&id).is_some_and(|f| std::path::Path::new(f).exists());
            let quiet = app.activity.lock().unwrap().get(&id).is_none_or(|a| a.last_output.elapsed() >= QUIET_AFTER);
            if !reported && quiet && bus::open_for(&app, &id).is_some_and(|t| t >= SILENT_START) {
                updates.push((id, "waiting".into(), true));
            }
        }

        for (task_id, status, real) in updates {
            // Its terminal ended while this round was being gathered: the exit already said
            // "idle", and a status read before it must not land on top.
            if !app.agent_terms.lock().unwrap().contains_key(&task_id) {
                continue;
            }
            // Its turn ended because the user has something to decide in a plan; or the plan is
            // running and its interviewer has nothing left to do (its card follows the tasks).
            let (asks, resting) = {
                let st = app.state.lock().unwrap();
                (raya_core::plan::waits_user(&st, &task_id), st.plans.iter().any(|p| p.rests(&task_id)))
            };
            let status = if status == "done" && asks { "waiting".to_string() } else { status };
            let changed = {
                let mut map = app.statuses.lock().unwrap();
                let prev = map.insert(task_id.clone(), status.clone());
                prev.as_deref() != Some(status.as_str())
            };
            if !changed {
                continue;
            }
            let _ = handle.emit("task-status", StatusEvent { task_id: task_id.clone(), status: status.clone() });
            // The card follows its agent into the column with the matching rule.
            let moved = {
                let mut st = app.state.lock().unwrap();
                if real && !resting && board::apply_status(&mut st, &task_id, &status, now_secs()) {
                    let _ = app.save(&st);
                    st.tasks.iter().find(|t| t.id == task_id).map(ColumnEvent::of)
                } else {
                    None
                }
            };
            if let Some(ev) = moved {
                let _ = handle.emit("task-column", ev);
            }
            let notify = app.state.lock().unwrap().settings.notifications;
            if notify && !resting && (status == "waiting" || status == "done") {
                let focused = handle
                    .get_webview_window("main")
                    .and_then(|w| w.is_focused().ok())
                    .unwrap_or(false);
                if !focused {
                    let title = app
                        .state
                        .lock()
                        .unwrap()
                        .tasks
                        .iter()
                        .find(|t| t.id == task_id)
                        .map(|t| t.title.clone())
                        .unwrap_or_default();
                    let en = app.english.load(std::sync::atomic::Ordering::Relaxed);
                    let title = match title.as_str() {
                        "" if en => "New task",
                        "" => "Nova tarefa",
                        named => named,
                    };
                    let body = match (status == "waiting", en) {
                        (true, true) => "is waiting for you",
                        (true, false) => "está esperando você",
                        (false, true) => "is done",
                        (false, false) => "terminou",
                    };
                    let _ = handle.notification().builder().title("Raya").body(format!("{title} {body}")).show();
                }
            }
        }
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // RAYA_DATA_DIR: a separate data folder (tests and development), which also allows a
    // second copy next to the installed Raya.
    let data_dir = std::env::var("RAYA_DATA_DIR").ok().filter(|d| !d.is_empty());
    let mut builder = tauri::Builder::default();
    if data_dir.is_none() {
        // One Raya at a time: two would overwrite each other's task list and hand out the
        // same ports. Opening it again brings the running window to the front.
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.show();
                let _ = w.set_focus();
            }
        }));
    }
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(move |app| {
            let dir = match &data_dir {
                Some(d) => std::path::PathBuf::from(d),
                None => app.path().app_data_dir()?,
            };
            crash::install(&dir);
            // What 0.8.5 wrote here, before its log of processes was taken out.
            for old in ["processes.log", "processes.old.log", "running", "last-close.txt"] {
                let _ = std::fs::remove_file(dir.join(old));
            }
            helper::set_programs(helper::Programs {
                x86_64: include_bytes!(concat!(env!("OUT_DIR"), "/raya-git-helper-x86_64")),
                aarch64: include_bytes!(concat!(env!("OUT_DIR"), "/raya-git-helper-aarch64")),
            });
            app.manage(DataDir(dir.clone()));
            let store = Store::new(&dir);
            let mut state = store.load();
            raya_core::usage::set_enabled(state.settings.claude_usage);
            state.plans.iter_mut().for_each(|p| p.tidy());
            // Older lists: give every project its columns and every task its card's place.
            if board::migrate(&mut state) {
                let _ = store.save(&state);
            }
            app.manage(App::new(store, exec::host_path(&dir.to_string_lossy(), "looks"), state, Some(app.handle().clone())));
            app.manage(PendingUpdate::default());
            start_status_watcher(app.handle().clone());
            Ok(())
        })
        // The page loading again (a reload) starts from no tabs: the terminals of the page
        // before it end here, or they would run with no tab and their tasks would open a
        // second agent beside them.
        .on_page_load(|webview, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Started) {
                if let Some(app) = webview.try_state::<App>() {
                    app.pty.kill_all();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            base_status,
            task_stop_waiting,
            task_sync_base,
            task_ask_sync,
            add_project,
            remove_project,
            create_task,
            task_update_draft,
            task_start,
            task_move,
            board_set_columns,
            task_pr_status,
            agent_hooks_remove,
            delete_task,
            open_task_terminal,
            open_shell,
            pty_write,
            pty_resize,
            pty_shown,
            pty_kill,
            task_changes,
            task_diff,
            task_merge,
            task_pr,
            open_vscode,
            open_folder,
            available_agents,
            current_branch,
            open_url,
            claude_usage,
            project_refresh_git,
            agent_install_command,
            agent_install,
            save_settings,
            update_check,
            update_install,
            memory_mb,
            list_branches,
            link_create,
            link_remove,
            links_pause,
            plans::plan_create,
            plans::plan_attach,
            plans::plan_answer,
            plans::plan_say,
            plans::plan_start,
            plans::plan_answer_finding,
            plans::plan_change,
            plans::plan_note_add,
            plans::plan_note_send,
            plans::plan_note_remove,
            deals::deal_send,
            deals::deal_retire,
            deals::deal_judge,
            deals::deal_again,
            deals::deal_image,
            deals::test_allow,
            plans::method_get,
            plans::method_set,
            plans::user_skills,
            link_log,
            port_open,
            listening_ports,
            paste_image,
            voice::voice_state,
            voice::voice_download,
            voice::voice_remove,
            voice::voice_transcribe,
            md::md_create,
            md::md_list,
            md::md_read,
            md::md_write,
            md::md_rename,
            md::md_discard_if_empty,
            crash_report,
            task_rename,
            task_new_file,
            set_language
        ])
        .build(tauri::generate_context!())
        .expect("error while building Raya")
        .run(|handle, event| {
            if let tauri::RunEvent::Exit = event {
                handle.state::<App>().pty.kill_all();
                exec::stop_all();
                helper::close_all();
            }
        });
}
