//! Deals, app side: runs what an agent proves, tests again when the base branch moves, and
//! tells the window. The rules live in `raya_core::deals`.

use crate::{err, plans, App, CmdResult};
use raya_core::deals::{self, Allowed, Check, Deal, Look, Saw, State as DealState};
use raya_core::{exec, git, tasks, AppState, Location, Project};
use serde::Serialize;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_notification::NotificationExt;

/// A deal as the window shows it.
#[derive(Serialize, Clone)]
pub struct Shown {
    #[serde(flatten)]
    deal: Deal,
    state: DealState,
    /// The task whose agent can put it right: the one that broke it, else the one that
    /// delivered it. None: both were deleted.
    helper: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct View {
    list: Vec<Shown>,
    /// Commands an agent wants Raya to run, waiting for the user's yes.
    asks: Vec<Allowed>,
    /// Projects being tested now.
    checking: Vec<String>,
}

fn helper(st: &AppState, d: &Deal) -> Option<String> {
    let there = |id: &&String| st.tasks.iter().any(|t| t.id == **id && t.draft.is_none());
    let by = d.broke.as_ref().and_then(|b| b.task_id.as_ref()).filter(there);
    by.or(Some(&d.task_id).filter(there)).cloned()
}

pub fn view(app: &App) -> View {
    let checking = app.checking.lock().unwrap().iter().cloned().collect();
    let st = app.state.lock().unwrap();
    View {
        list: st.deals.iter().map(|d| Shown { state: d.state(), helper: helper(&st, d), deal: d.clone() }).collect(),
        asks: st.allowed.iter().filter(|a| !a.yes).cloned().collect(),
        checking,
    }
}

pub fn emit(handle: &AppHandle) {
    let _ = handle.emit("deals-changed", view(&handle.state::<App>()));
}

fn tell_window(app: &App) {
    if let Some(h) = app.handle.lock().unwrap().as_ref() {
        emit(h);
    }
}

/// A plan started or changed: its sentences are deals from here on, and starting it is the
/// user's yes to the test commands on that screen.
pub fn plan_started(st: &mut AppState, plan_id: &str) {
    let Some(p) = st.plans.iter().find(|p| p.id == plan_id) else { return };
    let (project_id, tests) = (p.project_id.clone(), p.tests.clone());
    let Some(project) = st.projects.iter().find(|x| x.id == project_id).filter(|x| x.git) else { return };
    let tip = git::commit_of(&project.location, &project.base_branch).unwrap_or_default();
    deals::follow_plan(st, plan_id, &tip);
    for run in tests {
        deals::allow(st, &project_id, &run);
    }
}

/// This task has no plan, but was asked to put a deal right.
pub fn helps(app: &App, task_id: &str) -> bool {
    let st = app.state.lock().unwrap();
    !st.plans.iter().any(|p| p.has(task_id)) && deals::answers_for(&st, task_id)
}

// ---------- `raya plan prove` ----------

/// All the tests of one command, so the agent's own wait does not end first.
const PROVE_LIMIT: Duration = Duration::from_secs(530);

/// Runs what the agent of `task_id` proves, in its own folder, and answers it.
pub fn prove(handle: &AppHandle, task_id: &str, json: &str) -> (bool, String) {
    let app = handle.state::<App>();
    let shown = match deals::read_shown(json) {
        Ok(s) => s,
        Err(e) => return (false, e),
    };
    let Ok((project, task)) = app.project_and_task(task_id) else { return (false, "This task is not in Raya any more.".into()) };
    if !project.git {
        return (false, "Raya can only keep proofs in a project with git. Say how you proved each situation in the final report.".into());
    }
    let folder = project.location.with_path(task.worktree.clone());
    let started = std::time::Instant::now();
    let (mut out, mut good) = (Vec::new(), true);
    for s in shown {
        // Known, and allowed to run?
        let ready = {
            let mut st = app.state.lock().unwrap();
            let ready = place(&mut st, task_id, &s.proof).and_then(|()| {
                if !s.look.trim().is_empty() || deals::allowed(&mut st, &project.id, &s.test.run) {
                    return Ok(());
                }
                Err(format!("The user has not allowed Raya to run `{}` yet: they were just asked, on the project's board. Go on with the work and run this command again later. If they do not answer, say so in the final report.", s.test.run))
            });
            let _ = app.save(&st);
            ready
        };
        let done = ready.and_then(|()| if s.look.trim().is_empty() { Ok(run(&app, &folder, task_id, &s, PROVE_LIMIT.saturating_sub(started.elapsed()))) } else { keep_look(&app, &folder, task_id, &s) });
        good &= done.as_ref().is_ok_and(|said| !said.starts_with("NOT "));
        out.push(format!("- {}\n  {}", s.proof.trim(), done.unwrap_or_else(|e| e)));
        emit(handle);
    }
    (good, out.join("\n"))
}

/// Makes sure the sentence is one this task answers for.
fn place(st: &mut AppState, task_id: &str, text: &str) -> Result<(), String> {
    // A plan from before there were deals has none yet.
    if let Some(id) = st.plans.iter().find(|p| p.has(task_id)).map(|p| p.id.clone()) {
        plan_started(st, &id);
    }
    if deals::find(&mut st.deals, task_id, text).is_some() {
        return Ok(());
    }
    // Rasante: the user may ask for more once it started, and the agent proves that too.
    if let Some(p) = st.plans.iter_mut().find(|p| p.lead == task_id && p.skill == raya_core::plan::Skill::Rasante && p.phase == raya_core::plan::Phase::Running) {
        p.proofs.push(text.trim().to_string());
        let id = p.id.clone();
        plan_started(st, &id);
        return Ok(());
    }
    let mine: Vec<String> = st.deals.iter().filter(|d| d.task_id == task_id || d.sent.as_deref() == Some(task_id)).map(|d| format!("\"{}\"", d.text)).collect();
    Err(format!("That is not one of the situations agreed for this task. Copy it word for word. They are: {}", mine.join("; ")))
}

fn run(app: &App, folder: &Location, task_id: &str, s: &deals::Shown, limit: Duration) -> String {
    let Some(test) = deals::test_in(folder, &s.test) else { return format!("NOT RUN. There is no file {} in your folder.", s.test.file) };
    let saw = if limit < Duration::from_secs(5) { Saw::NotRun("There was no time left: prove fewer at once.".into()) } else { deals::run_test(folder, &s.test, limit) };
    let mut st = app.state.lock().unwrap();
    let Some(d) = deals::find(&mut st.deals, task_id, &s.proof) else { return "NOT KEPT: it left the plan meanwhile.".into() };
    let said = d.record(&s.test, test, saw);
    let _ = app.save(&st);
    said
}

/// Keeps the screenshot (the agent's own file may go) and leaves the rest to the user.
fn keep_look(app: &App, folder: &Location, task_id: &str, s: &deals::Shown) -> Result<String, String> {
    let from = s.look.trim();
    let ext = from.rsplit('.').next().unwrap_or("").to_lowercase();
    if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
        return Err("\"look\" has to be a .png, .jpg or .webp file.".into());
    }
    let full = if from.starts_with('/') || from.contains(':') { from.to_string() } else { format!("{}/{from}", folder.path()) };
    let bytes = std::fs::read(tasks::host_view(folder, &full)).map_err(|_| format!("Raya could not read {from}. Give the full path."))?;
    if bytes.len() > 8 << 20 {
        return Err("That picture is over 8 MB: send a smaller one.".into());
    }
    let mut st = app.state.lock().unwrap();
    let Some(d) = deals::find(&mut st.deals, task_id, &s.proof) else { return Err("It left the plan meanwhile.".into()) };
    let file = exec::host_path(&app.looks, &format!("{}.{ext}", d.id));
    std::fs::create_dir_all(&app.looks).and_then(|()| std::fs::write(&file, bytes)).map_err(err)?;
    (d.look, d.proof, d.sent) = (Some(Look { file, ok: None }), None, None);
    let _ = app.save(&st);
    Ok("SHOWN to the user, who will say if it is right. You can go on.".into())
}

// ---------- After the merge ----------

/// Notes what reached the base branch since it was last looked at.
pub fn note_arrived(app: &App, project: &Project) {
    if !project.git || project.base_branch.is_empty() {
        return;
    }
    let (open, list) = {
        let st = app.state.lock().unwrap();
        let open: Vec<Deal> = st.deals.iter().filter(|d| d.project_id == project.id && !d.landed).cloned().collect();
        (open, st.tasks.clone())
    };
    if open.is_empty() {
        return;
    }
    let Some(tip) = git::commit_of(&project.location, &project.base_branch) else { return };
    if open.iter().all(|d| d.looked == tip) {
        return;
    }
    let mut here = deals::arrived(&project.location, &project.base_branch, &tip, &open, &list);
    let mut st = app.state.lock().unwrap();
    // A task of a plan is told by the plan itself, too.
    let landed: Vec<String> = st.plans.iter().flat_map(|p| p.tasks.iter()).filter(|t| t.landed).filter_map(|t| t.task_id.clone()).collect();
    here.extend(open.iter().filter(|d| landed.contains(&d.task_id)).map(|d| d.id.clone()));
    for d in st.deals.iter_mut().filter(|d| open.iter().any(|o| o.id == d.id)) {
        d.landed |= here.contains(&d.id);
        d.looked = tip.clone();
    }
    let _ = app.save(&st);
    drop(st);
    if !here.is_empty() {
        tell_window(app);
    }
}

/// Tests the project's deals again if its base branch moved. Aside, one at a time per project;
/// a move that happens meanwhile is taken in before it stops.
pub fn check(app: &App, project_id: &str) {
    let Some(handle) = app.handle.lock().unwrap().clone() else { return };
    if next(app, project_id).is_none() || !app.checking.lock().unwrap().insert(project_id.into()) {
        return;
    }
    let project_id = project_id.to_string();
    std::thread::spawn(move || {
        let app = handle.state::<App>();
        while let Some((project, tip, mut deals_now, list, install)) = next(&app, &project_id) {
            emit(&handle);
            let failed = deals::check(&project, &tip, &mut deals_now, &list, install).err();
            let mut broke = Vec::new();
            {
                let mut st = app.state.lock().unwrap();
                for new in deals_now {
                    // Proven again, or set aside, while it was being tested: that wins.
                    let Some(d) = st.deals.iter_mut().find(|d| d.id == new.id && d.proof == new.proof) else { continue };
                    let was = d.check;
                    (d.check, d.checked, d.held, d.said, d.broke) = (new.check, new.checked, new.held, new.said, new.broke);
                    if let Some(e) = &failed {
                        (d.check, d.checked, d.said) = (Check::Unsure, tip.clone(), e.to_string());
                    }
                    if new.sent.is_none() {
                        d.sent = None;
                    }
                    if d.check == Check::Broken && was != Check::Broken && !d.retired {
                        broke.push(d.clone());
                    }
                }
                let _ = app.save(&st);
            }
            if !broke.is_empty() {
                // First what each one is now, then which ones are news.
                emit(&handle);
                let _ = handle.emit("deals-broke", broke.iter().map(|d| d.id.clone()).collect::<Vec<_>>());
                notify(&handle, &app, &broke);
            }
        }
        app.checking.lock().unwrap().remove(&project_id);
        emit(&handle);
    });
}

type Next = (Project, String, Vec<Deal>, Vec<raya_core::Task>, bool);

/// What there is to test in a project now. None: nothing.
fn next(app: &App, project_id: &str) -> Option<Next> {
    let (project, some) = {
        let st = app.state.lock().unwrap();
        let some = st.deals.iter().any(|d| d.project_id == project_id && d.kept());
        (st.projects.iter().find(|p| p.id == project_id && p.git && !p.base_branch.is_empty()).cloned()?, some)
    };
    if !some {
        return None;
    }
    let tip = git::commit_of(&project.location, &project.base_branch)?;
    let st = app.state.lock().unwrap();
    let list: Vec<Deal> = st.deals.iter().filter(|d| d.project_id == project_id && d.to_check(&tip)).cloned().collect();
    (!list.is_empty()).then(|| (project, tip, list, st.tasks.iter().filter(|t| t.project_id == project_id).cloned().collect(), st.settings.install_deps))
}

/// Outside the window, the system says it.
fn notify(handle: &AppHandle, app: &App, broke: &[Deal]) {
    let focused = handle.get_webview_window("main").and_then(|w| w.is_focused().ok()).unwrap_or(false);
    if focused || !app.state.lock().unwrap().settings.notifications {
        return;
    }
    let en = app.english.load(Ordering::Relaxed);
    let who = broke[0].broke.as_ref().map(|b| if b.task.is_empty() { b.subject.clone() } else { b.task.clone() }).unwrap_or_default();
    let body = match (broke.len(), who.is_empty(), en) {
        (1, false, true) => format!("{who} broke \"{}\"", broke[0].text),
        (1, false, false) => format!("{who} quebrou \"{}\"", broke[0].text),
        (1, true, true) => format!("Stopped holding: \"{}\"", broke[0].text),
        (1, true, false) => format!("Deixou de valer: \"{}\"", broke[0].text),
        (n, _, true) => format!("{n} agreements broke"),
        (n, _, false) => format!("{n} combinados quebraram"),
    };
    let _ = handle.notification().builder().title("Raya").body(body).show();
}

// ---------- What the user decides ----------

fn change(app: &App, id: &str, f: impl FnOnce(&mut Deal)) -> CmdResult<Deal> {
    let mut st = app.state.lock().unwrap();
    let d = st.deals.iter_mut().find(|d| d.id == id).ok_or("combinado não encontrado")?;
    f(d);
    let d = d.clone();
    app.save(&st)?;
    Ok(d)
}

/// Sends it to the agent that can put it right, or prove it.
#[tauri::command]
pub async fn deal_send(app: State<'_, App>, id: String) -> CmdResult<View> {
    let (to, text) = {
        let mut st = app.state.lock().unwrap();
        let d = st.deals.iter().find(|d| d.id == id).cloned().ok_or("combinado não encontrado")?;
        let to = helper(&st, &d).ok_or("a tarefa que cuidava disso foi apagada")?;
        let base = st.projects.iter().find(|p| p.id == d.project_id).map(|p| p.base_branch.clone()).unwrap_or_default();
        let wrong = d.check == Check::Broken || d.look.as_ref().is_some_and(|l| l.ok == Some(false));
        let text = if wrong { deals::fix_message(&d, &base) } else { deals::prove_message(&d) };
        if let Some(d) = st.deals.iter_mut().find(|d| d.id == id) {
            d.sent = Some(to.clone());
        }
        app.save(&st)?;
        (to, text)
    };
    plans::tell(&app, &to, &text);
    Ok(view(&app))
}

#[tauri::command]
pub async fn deal_retire(app: State<'_, App>, id: String, retired: bool) -> CmdResult<View> {
    let d = change(&app, &id, |d| d.retired = retired)?;
    if !retired {
        check(&app, &d.project_id);
    }
    Ok(view(&app))
}

/// The user looked at the picture.
#[tauri::command]
pub async fn deal_judge(app: State<'_, App>, id: String, ok: bool) -> CmdResult<View> {
    change(&app, &id, |d| {
        if let Some(l) = &mut d.look {
            l.ok = Some(ok);
        }
    })?;
    Ok(view(&app))
}

/// Runs again what could not be told.
#[tauri::command]
pub async fn deal_again(app: State<'_, App>, id: String) -> CmdResult<View> {
    let d = change(&app, &id, |d| d.checked.clear())?;
    check(&app, &d.project_id);
    Ok(view(&app))
}

#[tauri::command]
pub async fn deal_image(app: State<'_, App>, id: String) -> CmdResult<tauri::ipc::Response> {
    let file = app.state.lock().unwrap().deals.iter().find(|d| d.id == id).and_then(|d| d.look.clone()).ok_or("combinado não encontrado")?.file;
    std::fs::read(file).map(tauri::ipc::Response::new).map_err(err)
}

/// The user's answer about a test command. No: the agent is not asked for it again until it
/// tries again.
#[tauri::command]
pub async fn test_allow(app: State<'_, App>, project_id: String, run: String, yes: bool) -> CmdResult<View> {
    {
        let mut st = app.state.lock().unwrap();
        if yes {
            deals::allow(&mut st, &project_id, &run);
        } else {
            st.allowed.retain(|a| a.yes || a.project_id != project_id || a.run != run);
        }
        app.save(&st)?;
    }
    Ok(view(&app))
}
