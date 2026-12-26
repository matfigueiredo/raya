//! Agent links, app side: reads the requests a lead's `raya` command leaves in its bus folder,
//! types messages into the linked agents' terminals, notices when they finish, and hands the
//! final answers back. No model is involved here: it is plumbing, it costs no tokens.

use crate::{App, QUIET_AFTER};
use raya_core::links::{self, Request};
use raya_core::{Agent, AppState, Link, Location, Task};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter, Manager};

/// After this many messages without the user typing in the lead's terminal, sending stops.
const MAX_SENDS_WITHOUT_USER: u32 = 15;
/// Longest reply text the lead gets inline; the rest is saved to a file it can open.
const MAX_REPLY_CHARS: usize = 1500;

#[derive(Default)]
pub struct Bus {
    /// Task id -> where its bus folder is.
    paths: HashMap<String, Paths>,
    /// Target task -> the request it is working on for a lead.
    owed: HashMap<String, Owed>,
    /// Lead task -> things that happened to its requests, not yet handed over.
    inbox: HashMap<String, Vec<Inbound>>,
    waits: Vec<Wait>,
    sends_since_user: HashMap<String, u32>,
    /// Leads without a prompt hook (not Claude Code): the note to type into them once they are idle.
    notices: HashMap<String, String>,
    /// Tasks just sent something after their agent exited: the window tells the user.
    unheard: HashSet<String>,
    /// Link id -> messages and approximate tokens that went through it.
    counts: HashMap<String, (u32, u64)>,
    logs: HashMap<String, Vec<LogEntry>>,
}

#[derive(Clone)]
struct Paths {
    loc: Location,
    /// Bus folder of this task, inside its world and as Windows sees it.
    inside: String,
    win: String,
    turns_win: String,
    /// When its terminal opened: an agent still starting would lose what is typed.
    opened: Instant,
}

struct Owed {
    lead: String,
    since: Instant,
    told_needs_user: bool,
}

enum Inbound {
    Answer { from: String, text: String, exact: bool, took: Duration },
    NeedsUser { from: String },
    Closed { from: String },
}

impl Inbound {
    fn from(&self) -> &str {
        match self {
            Inbound::Answer { from, .. } | Inbound::NeedsUser { from } | Inbound::Closed { from } => from,
        }
    }
}

struct Wait {
    lead: String,
    req_id: String,
    /// Targets this wait is about (empty: any linked agent).
    names: Vec<String>,
    deadline: Instant,
}

#[derive(Serialize, Clone)]
pub struct LogEntry {
    /// "to": lead → target. "from": target → lead.
    pub dir: &'static str,
    pub text: String,
    pub tokens: u64,
    pub at: u64,
}

#[derive(Serialize, Clone)]
pub struct LinkView {
    pub id: String,
    pub from: String,
    pub to: String,
    pub msgs: u32,
    pub tokens: u64,
}

#[derive(Serialize, Clone)]
struct FlowEvent {
    link_id: String,
    dir: &'static str,
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn human(d: Duration) -> String {
    let s = d.as_secs();
    if s < 60 { format!("{s}s") } else { format!("{}m {:02}s", s / 60, s % 60) }
}

/// Called when a task's terminal starts: folders, the `raya` command, and where to look.
pub fn prepare(app: &App, task: &Task, loc: &Location) {
    let _ = links::prepare(loc, &task.id);
    if let (Ok((inside, win)), Ok((_, turns_win))) = (links::bus_dir(loc, &task.id), links::turns_file(loc, &task.id)) {
        let _ = std::fs::remove_file(&turns_win);
        // Requests left by a terminal that closed before they were read: too old to act on.
        for e in std::fs::read_dir(raya_core::exec::host_path(&win, "out")).into_iter().flatten().flatten() {
            let _ = std::fs::remove_file(e.path());
        }
        app.bus.lock().unwrap().paths.insert(task.id.clone(), Paths { loc: loc.clone(), inside, win, turns_win, opened: Instant::now() });
    }
}

/// Lets go of what was kept for tasks and links that no longer exist.
pub fn prune(app: &App, state: &AppState) {
    app.bus.lock().unwrap().prune(state);
}

impl Bus {
    fn prune(&mut self, state: &AppState) {
        let tasks: HashSet<&str> = state.tasks.iter().map(|t| t.id.as_str()).collect();
        let links: HashSet<&str> = state.links.iter().map(|l| l.id.as_str()).collect();
        self.paths.retain(|id, _| tasks.contains(id.as_str()));
        self.owed.retain(|id, o| tasks.contains(id.as_str()) && tasks.contains(o.lead.as_str()));
        self.inbox.retain(|id, _| tasks.contains(id.as_str()));
        self.waits.retain(|w| tasks.contains(w.lead.as_str()));
        self.sends_since_user.retain(|id, _| tasks.contains(id.as_str()));
        self.notices.retain(|id, _| tasks.contains(id.as_str()));
        self.counts.retain(|id, _| links.contains(id.as_str()));
        self.logs.retain(|id, _| links.contains(id.as_str()));
    }
}

/// The user typed in this task's terminal: the lead's message budget starts over.
pub fn user_typed(app: &App, task_id: &str) {
    app.bus.lock().unwrap().sends_since_user.remove(task_id);
}

pub fn views(app: &App, links: &[Link]) -> Vec<LinkView> {
    let bus = app.bus.lock().unwrap();
    links
        .iter()
        .map(|l| {
            let (msgs, tokens) = bus.counts.get(&l.id).copied().unwrap_or((0, 0));
            LinkView { id: l.id.clone(), from: l.from.clone(), to: l.to.clone(), msgs, tokens }
        })
        .collect()
}

pub fn log(app: &App, link_id: &str) -> Vec<LogEntry> {
    app.bus.lock().unwrap().logs.get(link_id).cloned().unwrap_or_default()
}

#[derive(Serialize, Clone)]
pub struct LinksPayload {
    pub links: Vec<LinkView>,
    pub handles: HashMap<String, String>,
}

pub fn payload(app: &App) -> LinksPayload {
    let (links, tasks) = {
        let st = app.state.lock().unwrap();
        (st.links.clone(), st.tasks.clone())
    };
    LinksPayload { links: views(app, &links), handles: links::handles(&tasks) }
}

pub fn emit_links(handle: &AppHandle) {
    let app = handle.state::<App>();
    let _ = handle.emit("links-changed", payload(&app));
}

/// Leaves the lead a one-line note about who it can reach; its next prompt picks it up.
pub fn notify_lead(app: &App, lead: &str) {
    let (targets, loc) = {
        let st = app.state.lock().unwrap();
        let handles = links::handles(&st.tasks);
        let targets: Vec<(String, String)> = st
            .links
            .iter()
            .filter(|l| l.from == lead)
            .filter_map(|l| st.tasks.iter().find(|t| t.id == l.to))
            .map(|t| (handles.get(&t.id).cloned().unwrap_or_default(), agent_name(t.agent).to_string()))
            .collect();
        let loc = st
            .tasks
            .iter()
            .find(|t| t.id == lead)
            .and_then(|t| st.projects.iter().find(|p| p.id == t.project_id))
            .map(|p| p.location.clone());
        (targets, loc)
    };
    let Some(loc) = loc else { return };
    let agent = app.state.lock().unwrap().tasks.iter().find(|t| t.id == lead).map(|t| t.agent);
    let text = links::lead_notice(&targets);
    match agent {
        // Claude Code: a hook adds the note to the user's next prompt, at no extra turn.
        Some(Agent::Claude) => {
            if let Ok((_, win)) = links::bus_dir(&loc, lead) {
                let _ = std::fs::create_dir_all(&win);
                let path = raya_core::exec::host_path(&win, "notice");
                let before = std::fs::read_to_string(&path).unwrap_or_default();
                let _ = std::fs::write(&path, with_lead_note(&before, &text));
            }
        }
        // The others have no such hook: the note is typed in once, when the agent is idle.
        Some(Agent::Codex | Agent::Gemini | Agent::Opencode | Agent::Copilot | Agent::Antigravity) => {
            let note = format!("{text} (Just reply \"ok\"; no action needed now.)");
            let mut bus = app.bus.lock().unwrap();
            let before = bus.notices.get(lead).cloned().unwrap_or_default();
            bus.notices.insert(lead.to_string(), with_lead_note(&before, &note));
        }
        _ => {}
    }
}

/// The notes waiting for an agent, with the note about its links replaced by `note` (only the
/// latest list of who it can reach matters). Anything else waiting, like "X was merged into
/// main", stays.
fn with_lead_note(before: &str, note: &str) -> String {
    let mut lines: Vec<&str> = before.lines().filter(|l| !l.trim().is_empty() && !l.starts_with("[Raya] ")).collect();
    lines.push(note);
    lines.join("\n")
}

/// How long an agent gets to start before anything is typed into it.
const START_UP: Duration = Duration::from_secs(8);

/// How long ago this task's terminal opened.
pub fn open_for(app: &App, task_id: &str) -> Option<Duration> {
    app.bus.lock().unwrap().paths.get(task_id).map(|p| p.opened.elapsed())
}

pub fn started_up(app: &App, task_id: &str) -> bool {
    app.bus.lock().unwrap().paths.get(task_id).is_none_or(|p| p.opened.elapsed() >= START_UP)
}

/// The user's decision was sent to this agent: it is working from now on, whatever its last
/// report said. Only for agents that report, whose next report takes it from here.
pub fn mark_working(app: &App, task: &Task) {
    let reports = task.agent == Agent::Claude || app.activity.lock().unwrap().get(&task.id).is_some_and(|a| a.file_status.is_some());
    let file = app.watched.lock().unwrap().get(&task.id).cloned();
    if let Some(file) = file.filter(|_| reports) {
        let _ = std::fs::write(file, "working");
    }
}

/// Tells a task's agent something. `now` false: Claude Code gets it along with the user's
/// next message (no extra turn); the others get it typed in once, when the agent is quiet.
/// `now` true (the user asked): typed in right away if the agent is quiet, else when it is.
pub fn tell(app: &App, task: &Task, loc: &Location, text: &str, now: bool) {
    if task.agent == Agent::Shell {
        return;
    }
    if task.agent == Agent::Claude && !now {
        if let Ok((_, win)) = links::bus_dir(loc, &task.id) {
            let _ = std::fs::create_dir_all(&win);
            let path = raya_core::exec::host_path(&win, "notice");
            let before = std::fs::read_to_string(&path).unwrap_or_default();
            let joined = if before.trim().is_empty() { text.to_string() } else { format!("{}\n{text}", before.trim_end()) };
            let _ = std::fs::write(&path, joined);
        }
        return;
    }
    // Only the shell is left in there: it waits for the agent to be opened again.
    let ended = raya_core::tasks::agent_ended(loc, &task.id);
    if now && ended && app.agent_terms.lock().unwrap().contains_key(&task.id) {
        app.bus.lock().unwrap().unheard.insert(task.id.clone());
    }
    if now && !ended {
        let term = app.agent_terms.lock().unwrap().get(&task.id).cloned();
        let quiet = app.activity.lock().unwrap().get(&task.id).map(|a| a.last_output.elapsed() >= QUIET_AFTER).unwrap_or(true);
        if let Some(term) = term {
            if quiet && started_up(app, &task.id) && !links::screen_asks_user(&screen_text(app, &task.id)) && type_message(app, &term, text) {
                return;
            }
        }
    }
    // A note already waiting (a lead's, say) is kept: this one is added to it.
    app.bus.lock().unwrap().notices.entry(task.id.clone()).and_modify(|n| *n = format!("{n}\n{text}")).or_insert_with(|| text.to_string());
}

/// The agent of this task has exited, whether its terminal is still open or not.
pub fn has_ended(app: &App, task_id: &str) -> bool {
    let loc = app.bus.lock().unwrap().paths.get(task_id).map(|p| p.loc.clone());
    loc.is_some_and(|loc| raya_core::tasks::agent_ended(&loc, task_id))
}

/// Types one pending note into an idle lead (agents without a prompt hook).
fn deliver_notices(app: &App) {
    let pending: Vec<(String, String)> = app.bus.lock().unwrap().notices.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    for (lead, text) in pending {
        let Some(term) = app.agent_terms.lock().unwrap().get(&lead).cloned() else { continue };
        let quiet = app.activity.lock().unwrap().get(&lead).map(|a| a.last_output.elapsed() >= QUIET_AFTER * 2).unwrap_or(true);
        if !quiet || !started_up(app, &lead) || has_ended(app, &lead) || links::screen_asks_user(&screen_text(app, &lead)) {
            continue;
        }
        app.bus.lock().unwrap().notices.remove(&lead);
        type_message(app, &term, &text);
    }
}

/// One paste (several lines stay one message), then Enter.
fn type_message(app: &App, term: &str, text: &str) -> bool {
    let paste = format!("\x1b[200~{}\x1b[201~", text.replace("\r\n", "\n"));
    if app.pty.write(term, paste.as_bytes()).is_err() {
        return false;
    }
    let pty = app.pty.clone();
    let term = term.to_string();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(350));
        let _ = pty.write(&term, b"\r");
    });
    true
}

fn agent_name(a: Agent) -> &'static str {
    match a {
        Agent::Claude => "Claude Code",
        Agent::Codex => "Codex",
        Agent::Gemini => "Gemini CLI",
        Agent::Opencode => "OpenCode",
        Agent::Copilot => "GitHub Copilot",
        Agent::Antigravity => "Antigravity",
        Agent::Shell => "terminal",
    }
}

fn write_reply(win: &str, id: &str, ok: bool, text: &str) {
    let dir = raya_core::exec::host_path(win, "in");
    let _ = std::fs::create_dir_all(&dir);
    let tmp = raya_core::exec::host_path(&dir, &format!("{id}.tmp"));
    let body = format!("{}\n{}\n", if ok { "ok" } else { "error" }, text.trim_end());
    if std::fs::write(&tmp, body).is_ok() {
        let _ = std::fs::rename(&tmp, raya_core::exec::host_path(&dir, &format!("{id}.txt")));
    }
}

/// One pass: new requests, finished targets, waits that can be answered. Runs every 700 ms.
pub fn tick(handle: &AppHandle) {
    let app = handle.state::<App>();
    let (tasks, links_all, paused) = {
        let st = app.state.lock().unwrap();
        (st.tasks.clone(), st.links.clone(), st.links_paused)
    };
    let handles = links::handles(&tasks);
    let task = |id: &str| tasks.iter().find(|t| t.id == id);
    let mut changed = false;
    deliver_notices(&app);
    let unheard = std::mem::take(&mut app.bus.lock().unwrap().unheard);
    for task_id in unheard {
        let _ = handle.emit("agent-ended", task_id);
    }

    // 1. New requests from leads. Only a task whose terminal is open can ask for something or
    // report: the folders of the others are not looked at.
    let open: HashSet<String> = app.agent_terms.lock().unwrap().keys().cloned().collect();
    let leads: Vec<(String, Paths)> = app.bus.lock().unwrap().paths.iter().filter(|(k, _)| open.contains(*k)).map(|(k, v)| (k.clone(), v.clone())).collect();
    for (lead, paths) in &leads {
        let Ok(entries) = std::fs::read_dir(raya_core::exec::host_path(&paths.win, "out")) else { continue };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            let Some(id) = name.strip_suffix(".req") else { continue };
            let raw = std::fs::read_to_string(e.path()).unwrap_or_default();
            let _ = std::fs::remove_file(e.path());
            let req = links::parse_request(id, &raw);
            changed |= handle_request(handle, &app, lead, paths, &req, &tasks, &links_all, &handles, paused);
        }
    }

    // 2. Targets working on a request: finished? asking the user? closed?
    let owed: Vec<(String, String, Instant)> =
        app.bus.lock().unwrap().owed.iter().map(|(t, o)| (t.clone(), o.lead.clone(), o.since)).collect();
    for (target, lead, since) in owed {
        let Some(t) = task(&target) else {
            app.bus.lock().unwrap().owed.remove(&target);
            continue;
        };
        let paths = app.bus.lock().unwrap().paths.get(&target).cloned();
        let open = !has_ended(&app, &target) && app.agent_terms.lock().unwrap().contains_key(&target);
        if !open {
            let mut bus = app.bus.lock().unwrap();
            bus.owed.remove(&target);
            bus.inbox.entry(lead).or_default().push(Inbound::Closed { from: target.clone() });
            continue;
        }
        let exact = paths.as_ref().map(|p| links::exact_answers(t.agent, &p.loc)).unwrap_or(false);
        let mut finished: Option<(String, bool)> = None;
        if exact {
            if let Some(p) = &paths {
                if let Ok(raw) = std::fs::read_to_string(&p.turns_win) {
                    let _ = std::fs::remove_file(&p.turns_win);
                    finished = Some((links::answer_from_turn(t.agent, &raw).unwrap_or_default(), true));
                }
            }
        } else {
            // Read from the screen: it reacted to the message and has been quiet since.
            let quiet = app
                .activity
                .lock()
                .unwrap()
                .get(&target)
                .map(|a| a.last_output > since + Duration::from_millis(800) && a.last_output.elapsed() >= QUIET_AFTER * 2)
                .unwrap_or(false);
            if quiet {
                let screen = screen_text(&app, &target);
                if !links::screen_asks_user(&screen) {
                    finished = Some((screen_tail(&screen), false));
                }
            }
        }
        if let Some((text, exact)) = finished {
            let mut bus = app.bus.lock().unwrap();
            bus.owed.remove(&target);
            bus.inbox.entry(lead).or_default().push(Inbound::Answer { from: target.clone(), text, exact, took: since.elapsed() });
            continue;
        }
        // Waiting on the user (a permission or a question)? Tell the lead once.
        let status = app.statuses.lock().unwrap().get(&target).cloned().unwrap_or_default();
        let asks = status == "waiting" || links::screen_asks_user(&screen_text(&app, &target));
        let mut bus = app.bus.lock().unwrap();
        if let Some(o) = bus.owed.get_mut(&target) {
            if asks && !o.told_needs_user {
                o.told_needs_user = true;
                bus.inbox.entry(lead).or_default().push(Inbound::NeedsUser { from: target.clone() });
            } else if !asks {
                o.told_needs_user = false;
            }
        }
    }

    // 3. Waits that can be answered now.
    let waits: Vec<Wait> = std::mem::take(&mut app.bus.lock().unwrap().waits);
    let mut keep = Vec::new();
    for w in waits {
        let Some(paths) = app.bus.lock().unwrap().paths.get(&w.lead).cloned() else { continue };
        let mut bus = app.bus.lock().unwrap();
        let wanted = |from: &str| w.names.is_empty() || w.names.iter().any(|n| n == from);
        let inbox = bus.inbox.entry(w.lead.clone()).or_default();
        let (ready, rest): (Vec<Inbound>, Vec<Inbound>) = std::mem::take(inbox).into_iter().partition(|i| wanted(i.from()));
        *inbox = rest;
        if !ready.is_empty() {
            drop(bus);
            let text = ready.iter().map(|i| describe(&app, &paths, &w.lead, i, &handles, &links_all)).collect::<Vec<_>>().join("\n\n");
            write_reply(&paths.win, &w.req_id, true, &text);
            changed = true;
            continue;
        }
        let pending: Vec<(String, Instant)> = bus
            .owed
            .iter()
            .filter(|(t, o)| o.lead == w.lead && wanted(t))
            .map(|(t, o)| (t.clone(), o.since))
            .collect();
        drop(bus);
        if pending.is_empty() {
            let text = if w.names.is_empty() {
                "Nothing pending: no linked agent is working on a request from you.".to_string()
            } else {
                format!("Nothing pending: {} is not working on a request from you.", at_names(&w.names, &handles))
            };
            write_reply(&paths.win, &w.req_id, true, &text);
        } else if Instant::now() >= w.deadline {
            let list = pending
                .iter()
                .map(|(t, s)| format!("@{} ({})", handles.get(t).cloned().unwrap_or_default(), human(s.elapsed())))
                .collect::<Vec<_>>()
                .join(", ");
            write_reply(&paths.win, &w.req_id, true, &format!("Still working: {list}. Run `raya wait` again to keep waiting."));
        } else {
            keep.push(w);
        }
    }
    app.bus.lock().unwrap().waits.extend(keep);

    // Reports no linked agent is waiting for: an agent of a plan spoke to the user on the plan's
    // screen; the others are dropped. While something is still to be typed into it, a turn that
    // ends is one from before (a plan given to an agent at work).
    let planned: HashMap<String, Agent> = {
        let st = app.state.lock().unwrap();
        st.tasks.iter().filter(|t| st.plans.iter().any(|p| p.has(&t.id))).map(|t| (t.id.clone(), t.agent)).collect()
    };
    let paths: Vec<(String, String)> = app.bus.lock().unwrap().paths.iter().filter(|(k, _)| open.contains(*k)).map(|(k, p)| (k.clone(), p.turns_win.clone())).collect();
    let owed: Vec<String> = app.bus.lock().unwrap().owed.keys().cloned().collect();
    for (task_id, turns) in paths {
        if owed.contains(&task_id) {
            continue;
        }
        let said = planned.get(&task_id).and_then(|agent| links::answer_from_turn(*agent, &std::fs::read_to_string(&turns).ok()?));
        // Nothing to show of that one, but its turn did end.
        let said = if app.bus.lock().unwrap().notices.contains_key(&task_id) { said.map(|_| String::new()) } else { said };
        let _ = std::fs::remove_file(turns);
        if let Some(text) = said {
            crate::plans::turn_ended(handle, &app, &task_id, &text);
        }
    }

    if changed {
        emit_links(handle);
    }
}

fn at_names(ids: &[String], handles: &HashMap<String, String>) -> String {
    ids.iter().map(|i| format!("@{}", handles.get(i).cloned().unwrap_or_default())).collect::<Vec<_>>().join(", ")
}

fn link_between<'a>(links: &'a [Link], from: &str, to: &str) -> Option<&'a Link> {
    links.iter().find(|l| l.from == from && l.to == to)
}

fn count(app: &App, link_id: &str, dir: &'static str, text: &str) -> u64 {
    let tokens = links::approx_tokens(text);
    let mut bus = app.bus.lock().unwrap();
    let c = bus.counts.entry(link_id.to_string()).or_insert((0, 0));
    c.0 += 1;
    c.1 += tokens;
    let log = bus.logs.entry(link_id.to_string()).or_default();
    let (shown, _) = links::clip(text, 600);
    log.push(LogEntry { dir, text: shown, tokens, at: now_secs() });
    if log.len() > 60 {
        log.remove(0);
    }
    tokens
}

/// Turns an event into the text the lead reads (and counts it on the link).
fn describe(app: &App, paths: &Paths, lead: &str, i: &Inbound, handles: &HashMap<String, String>, all: &[Link]) -> String {
    let h = |id: &str| handles.get(id).cloned().unwrap_or_default();
    let text = match i {
        Inbound::Answer { from, text, exact, took } => {
            let (short, cut) = links::clip(text, MAX_REPLY_CHARS);
            let mut out = if *exact {
                format!("@{} finished ({}):\n{}", h(from), human(*took), if short.is_empty() { "(no text)" } else { &short })
            } else {
                format!("@{} stopped ({}); approximate, read from its screen:\n{}", h(from), human(*took), short)
            };
            if cut {
                let file = format!("answer-{}-{}.md", h(from), now_secs());
                if std::fs::write(raya_core::exec::host_path(&paths.win, &file), text).is_ok() {
                    let sep = if paths.loc.is_unix() { "/" } else { "\\" };
                    out.push_str(&format!("\n[cut here; full answer in {}{sep}{file}]", paths.inside));
                }
            }
            out
        }
        Inbound::NeedsUser { from } => {
            format!("@{} is waiting for the user (a question or a permission in its terminal); it goes on once the user answers.", h(from))
        }
        Inbound::Closed { from } => format!("@{}'s terminal was closed before it answered.", h(from)),
    };
    if let Some(l) = link_between(all, lead, i.from()) {
        count(app, &l.id, "from", &text);
        flow(app, &l.id, "from");
    }
    text
}

fn flow(app: &App, link_id: &str, dir: &'static str) {
    if let Some(h) = app.handle.lock().unwrap().as_ref() {
        let _ = h.emit("link-flow", FlowEvent { link_id: link_id.to_string(), dir });
    }
}

fn screen_text(app: &App, task_id: &str) -> String {
    app.screens.lock().unwrap().get(task_id).map(|p| p.screen().contents()).unwrap_or_default()
}

/// The useful end of a screen: trailing blank lines dropped, at most 40 lines.
fn screen_tail(screen: &str) -> String {
    let lines: Vec<&str> = screen.lines().map(str::trim_end).collect();
    let end = lines.iter().rposition(|l| !l.is_empty()).map(|i| i + 1).unwrap_or(0);
    let start = end.saturating_sub(40);
    lines[start..end].join("\n")
}

#[allow(clippy::too_many_arguments)]
fn handle_request(
    handle: &AppHandle,
    app: &App,
    lead: &str,
    paths: &Paths,
    req: &Request,
    tasks: &[Task],
    all: &[Link],
    handles: &HashMap<String, String>,
    paused: bool,
) -> bool {
    let reply = |ok: bool, text: &str| write_reply(&paths.win, &req.id, ok, text);
    if req.op == "plan-prove" {
        // The project's tests run aside: this pass goes on with the other agents.
        let (handle, lead, text) = (handle.clone(), lead.to_string(), req.text.clone());
        let (win, id) = (paths.win.clone(), req.id.clone());
        std::thread::spawn(move || {
            let (ok, text) = crate::deals::prove(&handle, &lead, &text);
            write_reply(&win, &id, ok, &text);
        });
        return false;
    }
    if req.op.starts_with("plan-") {
        let (ok, text) = crate::plans::handle_request(handle, app, lead, req);
        reply(ok, &text);
        return false;
    }
    let targets: Vec<&Task> = all.iter().filter(|l| l.from == lead).filter_map(|l| tasks.iter().find(|t| t.id == l.to)).collect();
    let h = |id: &str| handles.get(id).cloned().unwrap_or_default();
    let linked_list = || {
        if targets.is_empty() {
            "none (the user links agents in Raya)".to_string()
        } else {
            targets.iter().map(|t| format!("@{}", h(&t.id))).collect::<Vec<_>>().join(", ")
        }
    };
    let find = |name: &str| targets.iter().find(|t| h(&t.id) == name).copied();

    match req.op.as_str() {
        "list" => {
            if targets.is_empty() {
                reply(true, &format!("Linked agents: {}.", linked_list()));
                return false;
            }
            let statuses = app.statuses.lock().unwrap().clone();
            let owed = app.bus.lock().unwrap().owed.iter().map(|(k, v)| (k.clone(), v.lead.clone())).collect::<HashMap<_, _>>();
            let open = app.agent_terms.lock().unwrap().clone();
            let lines = targets
                .iter()
                .map(|t| {
                    let state = if !open.contains_key(&t.id) {
                        "not open".to_string()
                    } else if owed.get(&t.id).map(String::as_str) == Some(lead) {
                        "working on your request".to_string()
                    } else {
                        statuses.get(&t.id).cloned().unwrap_or_else(|| "idle".into())
                    };
                    format!("@{} ({}): {}", h(&t.id), agent_name(t.agent), state)
                })
                .collect::<Vec<_>>()
                .join("\n");
            reply(true, &lines);
            false
        }
        "wait" => {
            let mut names = Vec::new();
            for n in &req.to {
                match find(n) {
                    Some(t) => names.push(t.id.clone()),
                    None => {
                        reply(false, &format!("No linked agent named @{n}. Linked: {}.", linked_list()));
                        return false;
                    }
                }
            }
            app.bus.lock().unwrap().waits.push(Wait {
                lead: lead.to_string(),
                req_id: req.id.clone(),
                names,
                deadline: Instant::now() + Duration::from_secs(req.max_secs.saturating_sub(3).max(2)),
            });
            false
        }
        "send" | "ask" => {
            let name = req.to.first().cloned().unwrap_or_default();
            let Some(target) = find(&name) else {
                reply(false, &format!("No linked agent named @{name}. Linked: {}.", linked_list()));
                return false;
            };
            if paused {
                reply(false, "The user paused agent links in Raya. Nothing was sent.");
                return false;
            }
            if req.text.trim().is_empty() {
                reply(false, "Empty message: nothing was sent.");
                return false;
            }
            let sent = app.bus.lock().unwrap().sends_since_user.get(lead).copied().unwrap_or(0);
            if sent >= MAX_SENDS_WITHOUT_USER {
                reply(false, &format!("Limit reached: {MAX_SENDS_WITHOUT_USER} messages without the user. Check with the user before sending more."));
                return false;
            }
            let Some(term) = app.agent_terms.lock().unwrap().get(&target.id).cloned() else {
                reply(false, &format!("@{name} is not open in Raya. Ask the user to open that task."));
                return false;
            };
            if has_ended(app, &target.id) {
                reply(false, &format!("@{name} has exited; only its terminal is still open. Ask the user to close that terminal and open the task again."));
                return false;
            }
            if app.bus.lock().unwrap().owed.get(&target.id).is_some_and(|o| o.lead != lead) {
                reply(false, &format!("@{name} is busy with another agent's request. Try again later."));
                return false;
            }
            let status = app.statuses.lock().unwrap().get(&target.id).cloned().unwrap_or_default();
            if status == "waiting" || links::screen_asks_user(&screen_text(app, &target.id)) {
                reply(false, &format!("@{name} is waiting for the user (a question or a permission). Nothing was typed into it; try again later."));
                return false;
            }

            let text = links::delivered_text(&h(lead), &req.text);
            if let Some(p) = app.bus.lock().unwrap().paths.get(&target.id) {
                let _ = std::fs::remove_file(&p.turns_win);
            }
            if !type_message(app, &term, &text) {
                reply(false, &format!("Could not type into @{name}'s terminal."));
                return false;
            }
            {
                let mut bus = app.bus.lock().unwrap();
                bus.owed.insert(target.id.clone(), Owed { lead: lead.to_string(), since: Instant::now(), told_needs_user: false });
                *bus.sends_since_user.entry(lead.to_string()).or_insert(0) += 1;
                bus.inbox.entry(lead.to_string()).or_default().retain(|i| i.from() != target.id);
            }
            if let Some(l) = link_between(all, lead, &target.id) {
                count(app, &l.id, "to", &text);
                flow(app, &l.id, "to");
            }
            if req.op == "ask" {
                app.bus.lock().unwrap().waits.push(Wait {
                    lead: lead.to_string(),
                    req_id: req.id.clone(),
                    names: vec![target.id.clone()],
                    deadline: Instant::now() + Duration::from_secs(req.max_secs.saturating_sub(3).max(2)),
                });
            } else {
                reply(true, &format!("Sent to @{name}. Run `raya wait` for the answer."));
            }
            let _ = handle;
            true
        }
        _ => {
            reply(false, "Unknown command. Run `raya --help`.");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// On a real terminal: what is said to an agent reaches it, and nothing reaches the shell
    /// it leaves behind when it exits.
    #[cfg(unix)]
    #[test]
    fn nothing_is_typed_into_a_terminal_without_its_agent() {
        let dir = std::env::temp_dir().join(format!("raya-tell-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let id = raya_core::tasks::new_id();
        let task: Task = serde_json::from_value(serde_json::json!({ "id": id, "project_id": "p", "title": "a", "branch": "", "worktree": "", "agent": "codex", "port": 0, "install_deps": false, "created_at": 0 })).unwrap();
        let loc = Location::Local { path: dir.to_string_lossy().into() };
        let app = App::new(raya_core::store::Store::new(&dir), String::new(), AppState::default(), None);
        let (tx, typed) = std::sync::mpsc::channel();
        let spec = raya_pty::SpawnSpec { program: "cat".into(), args: vec![], cwd: None, env: vec![], cols: 80, rows: 24 };
        app.pty.spawn("term", spec, move |bytes| drop(tx.send(String::from_utf8_lossy(&bytes).to_string())), |_| {}).unwrap();
        app.agent_terms.lock().unwrap().insert(id.clone(), "term".into());
        let seen = |wait: u64| {
            let (mut all, end) = (String::new(), Instant::now() + Duration::from_millis(wait));
            while let Ok(text) = typed.recv_timeout(end.saturating_duration_since(Instant::now())) {
                all.push_str(&text);
            }
            all
        };

        tell(&app, &task, &loc, "first message", true);
        assert!(seen(1500).contains("first message"));

        let ended = format!("{}.ended", raya_core::tasks::status_file(&loc, &id).unwrap());
        std::fs::create_dir_all(std::path::Path::new(&ended).parent().unwrap()).unwrap();
        std::fs::write(&ended, "").unwrap();
        tell(&app, &task, &loc, "rm -rf everything", true);
        let after = seen(1000);
        let waits = app.bus.lock().unwrap().notices.get(&id).cloned();
        std::fs::remove_file(&ended).unwrap();
        app.pty.kill_all();
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(after, "");
        assert_eq!(waits.as_deref(), Some("rm -rf everything"), "kept for when the agent is back");
    }

    #[test]
    fn deleted_tasks_and_links_are_let_go() {
        let task = |id: &str| serde_json::json!({ "id": id, "project_id": "p", "title": id, "branch": "", "worktree": "", "agent": "claude", "port": 0, "install_deps": false, "created_at": 0 });
        let state: AppState = serde_json::from_value(serde_json::json!({ "tasks": [task("a"), task("b")], "links": [{ "id": "l1", "from": "a", "to": "b" }] })).unwrap();
        let owed = |lead: &str| Owed { lead: lead.into(), since: Instant::now(), told_needs_user: false };
        let mut bus = Bus::default();
        for id in ["a", "b", "gone"] {
            let loc = Location::Local { path: "/x".into() };
            bus.paths.insert(id.into(), Paths { loc, inside: String::new(), win: String::new(), turns_win: String::new(), opened: Instant::now() });
            bus.notices.insert(id.into(), "note".into());
            bus.inbox.insert(id.into(), vec![]);
            bus.sends_since_user.insert(id.into(), 1);
        }
        bus.owed.insert("b".into(), owed("a"));
        bus.owed.insert("a".into(), owed("gone"));
        for id in ["l1", "l-gone"] {
            bus.counts.insert(id.into(), (1, 1));
            bus.logs.insert(id.into(), vec![]);
        }
        bus.prune(&state);
        let kept = |mut ids: Vec<&String>| {
            ids.sort();
            ids.into_iter().cloned().collect::<Vec<_>>()
        };
        assert_eq!(kept(bus.paths.keys().collect()), ["a", "b"]);
        assert_eq!(kept(bus.notices.keys().collect()), ["a", "b"]);
        assert_eq!(kept(bus.inbox.keys().collect()), ["a", "b"]);
        assert_eq!(kept(bus.sends_since_user.keys().collect()), ["a", "b"]);
        assert_eq!(kept(bus.owed.keys().collect()), ["b"]);
        assert_eq!(kept(bus.counts.keys().collect()), ["l1"]);
        assert_eq!(kept(bus.logs.keys().collect()), ["l1"]);
    }
}
