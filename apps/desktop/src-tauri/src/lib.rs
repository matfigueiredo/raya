mod bus;
mod memory;

use raya_core::exec;
use raya_core::git::{self, FileChange};
use raya_core::store::Store;
use raya_core::tasks::{self, Launch, NewTask};
use raya_core::{Agent, AppState, Link, Location, Project, Settings, Task};
use raya_pty::{PtyManager, SpawnSpec};
use serde::Serialize;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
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
}

struct Activity {
    last_output: Instant,
    bell: bool,
    /// Set when a bell was reported as "waiting": output that is part of the same screen
    /// update must not flip the task back to "working" (and notify twice).
    held: Option<Instant>,
}

/// After this long with no output, an agent without hooks is taken to be waiting for you.
const QUIET_AFTER: Duration = Duration::from_millis(2500);

impl App {
    fn save(&self, state: &AppState) -> CmdResult<()> {
        self.store.save(state).map_err(err)
    }

    fn project_and_task(&self, task_id: &str) -> CmdResult<(Project, Task)> {
        let st = self.state.lock().unwrap();
        let task = st.tasks.iter().find(|t| t.id == task_id).cloned().ok_or("tarefa não encontrada")?;
        let project = st.projects.iter().find(|p| p.id == task.project_id).cloned().ok_or("projeto não encontrado")?;
        Ok((project, task))
    }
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

#[derive(Serialize, Clone)]
struct ExitEvent {
    id: String,
    code: Option<u32>,
}

#[tauri::command]
async fn get_state(app: State<'_, App>) -> CmdResult<StateView> {
    let st = app.state.lock().unwrap().clone();
    Ok(StateView {
        projects: st.projects.clone(),
        tasks: st.tasks.clone(),
        statuses: app.statuses.lock().unwrap().clone(),
        distros: if cfg!(windows) { exec::wsl_distros() } else { vec![] },
        links: bus::views(&app, &st.links),
        handles: raya_core::links::handles(&st.tasks),
        links_paused: st.links_paused,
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
        Location::Wsl { distro, path: linux }
    } else {
        exec::location_from_picked(&path)
    };
    if exec::run(&picked, "true", &[]).is_err() && matches!(picked, Location::Wsl { .. }) {
        return Err("pasta não encontrada".into());
    }
    if let Location::Windows { path } | Location::Local { path } = &picked {
        if !std::path::Path::new(path).is_dir() {
            return Err("pasta não encontrada".into());
        }
    }

    // A repository without any commit cannot have worktrees yet: treat it like a plain folder
    // and offer the same choice (make the first commit, or use it without git).
    let (location, branch, git) = match git::repo_info(&picked).ok().filter(|_| git::has_commits(&picked)) {
        Some(info) => (picked.with_path(info.toplevel.clone()), info.branch, true),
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
    let name = location.path().trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().unwrap_or("projeto").to_string();
    let mut st = app.state.lock().unwrap();
    if st.projects.iter().any(|p| p.location == location) {
        return Err("esse projeto já está na lista".into());
    }
    let project = Project { id: uuid::Uuid::new_v4().to_string(), name, location, base_branch: branch, git };
    st.projects.push(project.clone());
    app.save(&st)?;
    Ok(project)
}

#[tauri::command]
async fn save_settings(app: State<'_, App>, settings: Settings) -> CmdResult<()> {
    let mut st = app.state.lock().unwrap();
    st.settings = settings;
    app.save(&st)
}

#[tauri::command]
async fn remove_project(app: State<'_, App>, project_id: String) -> CmdResult<()> {
    // Removes the project and its tasks from Raya's list only. Nothing on disk is touched:
    // the project folder, the task worktrees and their branches stay where they are.
    let mut st = app.state.lock().unwrap();
    st.tasks.retain(|t| t.project_id != project_id);
    st.projects.retain(|p| p.id != project_id);
    let tasks: Vec<String> = st.tasks.iter().map(|t| t.id.clone()).collect();
    st.links.retain(|l| tasks.contains(&l.from) && tasks.contains(&l.to));
    app.save(&st)
}

#[tauri::command]
async fn list_branches(app: State<'_, App>, project_id: String) -> CmdResult<Vec<String>> {
    let loc = {
        let st = app.state.lock().unwrap();
        st.projects.iter().find(|p| p.id == project_id).map(|p| p.location.clone()).ok_or("projeto não encontrado")?
    };
    git::branches(&loc).map_err(err)
}

#[tauri::command]
async fn create_task(app: State<'_, App>, input: NewTask) -> CmdResult<Task> {
    let (snapshot, project) = {
        let st = app.state.lock().unwrap();
        let p = st.projects.iter().find(|p| p.id == input.project_id).cloned().ok_or("projeto não encontrado")?;
        (st.clone(), p)
    };
    let task = tasks::create_task(&snapshot, &project, &input).map_err(err)?;
    let mut st = app.state.lock().unwrap();
    st.tasks.push(task.clone());
    app.save(&st)?;
    Ok(task)
}

#[tauri::command]
async fn delete_task(app: State<'_, App>, task_id: String) -> CmdResult<()> {
    let (project, task) = app.project_and_task(&task_id)?;
    app.watched.lock().unwrap().remove(&task_id);
    tasks::remove_task(&project, &task).map_err(err)?;
    let leads: Vec<String> = {
        let mut st = app.state.lock().unwrap();
        st.tasks.retain(|t| t.id != task_id);
        let leads = st.links.iter().filter(|l| l.to == task_id).map(|l| l.from.clone()).collect();
        st.links.retain(|l| l.from != task_id && l.to != task_id);
        app.save(&st)?;
        leads
    };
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
        app.activity.lock().unwrap().insert(tid.clone(), Activity { last_output: Instant::now(), bell: false, held: None });
    }
    let spawned_for = activity_id.clone();
    if let Some(tid) = &task_id {
        app.agent_terms.lock().unwrap().insert(tid.clone(), term_id.to_string());
        app.screens.lock().unwrap().insert(tid.clone(), vt100::Parser::new(rows.max(2), cols.max(2), 0));
    }
    let screen_id = task_id.clone();
    let registered = task_id.clone();
    let exit_term = term_id.to_string();
    app.pty
        .spawn(
            term_id,
            spec,
            move |bytes| {
                if let Some(tid) = &activity_id {
                    let app = hd.state::<App>();
                    // Only while the terminal is alive: output flushed after the exit must not
                    // bring the entry back (the task would show "waiting" forever).
                    let mut map = app.activity.lock().unwrap();
                    if let Some(a) = map.get_mut(tid) {
                        a.last_output = Instant::now();
                        if bytes.contains(&0x07) {
                            a.bell = true;
                        }
                    }
                    drop(map);
                }
                if let Some(tid) = &screen_id {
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
                        if terms.get(&task_id) == Some(&exit_term) {
                            terms.remove(&task_id);
                            state.screens.lock().unwrap().remove(&task_id);
                        }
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
    let (project, task) = app.project_and_task(&task_id)?;
    // In a project without git every task works in the same folder.
    let shared_folder = !project.git
        && app.state.lock().unwrap().tasks.iter().any(|t| t.id != task.id && t.project_id == task.project_id && t.agent == task.agent);
    bus::prepare(&app, &task, &project.location);
    let launch = tasks::task_launch(&project, &task, task.started, shared_folder).map_err(err)?;
    let by_activity = task.agent != Agent::Shell && !task.agent.has_hooks();
    spawn_terminal(&handle, &app, &term_id, launch, cols, rows, on_data, Some(task_id.clone()), by_activity)?;
    if task.agent.has_hooks() {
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
        let folder = task.as_ref().map(|t| t.worktree.clone()).unwrap_or_else(|| p.location.path().to_string());
        (p.location.clone(), folder, task)
    };
    let launch = tasks::shell_launch(&location, &folder, task.as_ref());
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
        bus::user_typed(&app, &task);
    }
    app.pty.write(&id, data.as_bytes()).map_err(err)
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

#[tauri::command]
fn pty_kill(app: State<'_, App>, id: String) -> CmdResult<()> {
    app.pty.kill(&id).map_err(err)
}

fn task_location(project: &Project, task: &Task) -> Location {
    project.location.with_path(task.worktree.clone())
}

#[tauri::command]
async fn task_changes(app: State<'_, App>, task_id: String) -> CmdResult<Vec<FileChange>> {
    let (project, task) = app.project_and_task(&task_id)?;
    if !project.git {
        return Ok(vec![]);
    }
    git::changes(&task_location(&project, &task), &project.base_branch).map_err(err)
}

#[tauri::command]
async fn task_diff(app: State<'_, App>, task_id: String) -> CmdResult<String> {
    let (project, task) = app.project_and_task(&task_id)?;
    if !project.git {
        return Ok(String::new());
    }
    git::diff(&task_location(&project, &task), &project.base_branch).map_err(err)
}

#[tauri::command]
async fn task_merge(app: State<'_, App>, task_id: String) -> CmdResult<String> {
    let (project, task) = app.project_and_task(&task_id)?;
    git::merge_into_base(&project.location, &task_location(&project, &task), &project.base_branch, &task.branch)
        .map_err(err)
}

#[tauri::command]
async fn task_pr(app: State<'_, App>, task_id: String) -> CmdResult<String> {
    let (project, task) = app.project_and_task(&task_id)?;
    git::open_pr(&task_location(&project, &task), &task.branch, &project.base_branch).map_err(err)
}

#[tauri::command]
async fn open_vscode(app: State<'_, App>, task_id: String) -> CmdResult<()> {
    let (project, task) = app.project_and_task(&task_id)?;
    tasks::open_in_vscode(&project.location, &task.worktree).map_err(err)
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
    let distros: Vec<String> = {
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
    };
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
        let mut updates: Vec<(String, String)> = Vec::new();

        // Agents with hooks write their state to a file.
        let watched: Vec<(String, String)> =
            app.watched.lock().unwrap().iter().map(|(k, v)| (k.clone(), v.clone())).collect();
        for (task_id, file) in watched {
            if let Ok(raw) = std::fs::read_to_string(&file) {
                let status = raw.trim().to_string();
                if !status.is_empty() {
                    updates.push((task_id, status));
                }
            }
        }

        // The others: output flowing means working; quiet, or the terminal bell, means waiting for you.
        {
            let mut activity = app.activity.lock().unwrap();
            let statuses = app.statuses.lock().unwrap();
            for (task_id, a) in activity.iter_mut() {
                let status = if a.bell {
                    a.bell = false;
                    a.held = Some(Instant::now());
                    "waiting"
                } else if let Some(since) = a.held {
                    // Stay "waiting" until output arrives well after the bell.
                    if a.last_output > since + Duration::from_millis(1500) {
                        a.held = None;
                        "working"
                    } else {
                        continue;
                    }
                } else if a.last_output.elapsed() < QUIET_AFTER {
                    "working"
                } else if statuses.get(task_id).map(String::as_str) == Some("working") {
                    "waiting"
                } else {
                    continue;
                };
                updates.push((task_id.clone(), status.to_string()));
            }
        }

        for (task_id, status) in updates {
            let changed = {
                let mut map = app.statuses.lock().unwrap();
                let prev = map.insert(task_id.clone(), status.clone());
                prev.as_deref() != Some(status.as_str())
            };
            if !changed {
                continue;
            }
            let _ = handle.emit("task-status", StatusEvent { task_id: task_id.clone(), status: status.clone() });
            let notify = app.state.lock().unwrap().settings.notifications;
            if notify && (status == "waiting" || status == "done") {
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
                    let body = if status == "waiting" { "está esperando você" } else { "terminou" };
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
            let store = Store::new(&dir);
            let state = store.load();
            app.manage(App {
                store,
                state: Mutex::new(state),
                pty: PtyManager::new(),
                watched: Mutex::new(HashMap::new()),
                statuses: Mutex::new(HashMap::new()),
                activity: Mutex::new(HashMap::new()),
                agent_terms: Mutex::new(HashMap::new()),
                screens: Mutex::new(HashMap::new()),
                bus: Mutex::new(bus::Bus::default()),
                handle: Mutex::new(Some(app.handle().clone())),
            });
            app.manage(PendingUpdate::default());
            start_status_watcher(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            add_project,
            remove_project,
            create_task,
            delete_task,
            open_task_terminal,
            open_shell,
            pty_write,
            pty_resize,
            pty_kill,
            task_changes,
            task_diff,
            task_merge,
            task_pr,
            open_vscode,
            available_agents,
            save_settings,
            update_check,
            update_install,
            memory_mb,
            list_branches,
            link_create,
            link_remove,
            links_pause,
            link_log,
            port_open,
            listening_ports
        ])
        .build(tauri::generate_context!())
        .expect("error while building Raya")
        .run(|handle, event| {
            if let tauri::RunEvent::Exit = event {
                handle.state::<App>().pty.kill_all();
            }
        });
}
