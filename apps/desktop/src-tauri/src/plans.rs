//! Plans, app side: what an agent shows through `raya plan` reaches the window, and what the
//! user decides is typed into that agent's terminal. The rules live in `raya_core::plan`.

use crate::{bus, deals, err, now_secs, App, CmdResult};
use raya_core::links::{self, Request};
use raya_core::plan::{self, Kept, Phase, Plan, PlanTask, Skill};
use raya_core::tasks::{self, NewTask};
use raya_core::{board, git, hooks, After, Agent, AppState, PrState, Project, Task};
use serde::Serialize;
use std::collections::{HashMap, HashSet};
use tauri::{AppHandle, Emitter, Manager, State};

/// What a decision left behind, for the window to follow.
#[derive(Serialize, Default)]
pub struct Step {
    pub plans: Vec<Plan>,
    /// Cards made or changed.
    pub tasks: Vec<Task>,
    /// Cards that left (they had not started).
    pub gone: Vec<String>,
    /// Cards to start now.
    pub start: Vec<String>,
}

pub fn emit(handle: &AppHandle) {
    let plans = handle.state::<App>().state.lock().unwrap().plans.clone();
    let _ = handle.emit("plans-changed", plans);
}

/// The end of a turn of `task_id`, with the agent's final message: the plan's screen shows it.
pub fn turn_ended(handle: &AppHandle, app: &App, task_id: &str, text: &str) {
    {
        let mut st = app.state.lock().unwrap();
        let Some(p) = st.plans.iter_mut().find(|p| p.has(task_id)) else { return };
        if !p.turn_ended(task_id, text) {
            return;
        }
        let _ = app.save(&st);
    }
    emit(handle);
}

/// A `raya plan …` from the terminal of `task_id`.
pub fn handle_request(handle: &AppHandle, app: &App, task_id: &str, req: &Request) -> (bool, String) {
    let op = req.op.trim_start_matches("plan-");
    // Asked to put something right that was agreed in a plan of somebody else.
    if op == "guide" && deals::helps(app, task_id) {
        return (true, raya_core::deals::PROVE_HELP.into());
    }
    let answer = {
        let mut st = app.state.lock().unwrap();
        let AppState { plans, methods, kept, tasks, projects, .. } = &mut *st;
        let Some(p) = plans.iter_mut().find(|p| p.has(task_id)) else {
            return (false, "This task has no plan in Raya. Work as usual, without `raya plan`.".into());
        };
        let first = p.unheard(task_id);
        if first {
            p.heard.push(task_id.to_string());
        }
        if op == "guide" {
            let agent = tasks.iter().find(|t| t.id == task_id).map_or(p.agent, |t| t.agent);
            let reads = projects.iter().find(|x| x.id == p.project_id).is_some_and(|x| links::exact_answers(agent, &x.location));
            let mut text = p.guide(task_id, methods, kept, reads);
            if (p.skill == Skill::Rasante || p.lead != task_id) && projects.iter().any(|x| x.id == p.project_id && x.git) {
                text = format!("{text}\n\n{}", raya_core::deals::PROVE_HELP);
            }
            if first {
                let _ = app.save(&st);
            }
            return (true, text);
        }
        let title = p.title.clone();
        let result = p.receive(task_id, op, &req.text);
        if result.is_ok() {
            // The plan's card carries the short name the agent gave it.
            if p.title != title {
                if let Some(t) = tasks.iter_mut().find(|t| t.id == p.lead) {
                    t.title = p.title.clone();
                }
            }
            let _ = app.save(&st);
        }
        result
    };
    match answer {
        Ok(text) => {
            emit(handle);
            (true, text)
        }
        Err(text) => (false, text),
    }
}

fn find<'a>(st: &'a mut AppState, id: &str) -> CmdResult<&'a mut Plan> {
    st.plans.iter_mut().find(|p| p.id == id).ok_or_else(|| "plano não encontrado".to_string())
}

/// Says something to a task's agent, now or as soon as it can listen.
pub fn tell(app: &App, task_id: &str, text: &str) {
    if let Ok((project, task)) = app.project_and_task(task_id) {
        bus::tell(app, &task, &project.location, text, true);
        if !bus::has_ended(app, task_id) {
            bus::mark_working(app, &task);
        }
    }
}

fn step(app: &App) -> Step {
    Step { plans: app.state.lock().unwrap().plans.clone(), ..Default::default() }
}

/// A plan with nothing in it but the request.
fn blank(project_id: String, ask: String, skill: Skill, agent: Agent, lang: &str) -> Plan {
    Plan {
        id: tasks::new_id(),
        project_id,
        title: tasks::title_from_prompt(&ask),
        ask,
        skill,
        lang: if lang == "en" { "en".into() } else { "pt".into() },
        agent,
        lead: String::new(),
        phase: Phase::Talking,
        created_at: now_secs(),
        known: vec![],
        assumed: vec![],
        open: vec![],
        questions: vec![],
        change: String::new(),
        proofs: vec![],
        tests: vec![],
        out: vec![],
        tasks: vec![],
        finding: None,
        proposal: None,
        context: vec![],
        notes: String::new(),
        heard: vec![],
        named: false,
        talk: vec![],
        before: 0,
        showed: vec![],
    }
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn plan_create(app: State<'_, App>, project_id: String, ask: String, skill: Skill, agent: Agent, lang: String, in_project: bool, install_deps: bool) -> CmdResult<Step> {
    let ask = ask.trim().to_string();
    if ask.is_empty() || agent == Agent::Shell {
        return Err("escreva o pedido e escolha um agente".into());
    }
    let mut p = blank(project_id.clone(), ask, skill, agent, &lang);
    // Mergulho only reads: it needs no copy of the project of its own.
    let talk_only = skill == Skill::Mergulho;
    let input = NewTask {
        project_id,
        prompt: p.lead_prompt(),
        agent,
        branch: None,
        existing_branch: false,
        install_deps: install_deps && !talk_only,
        draft: false,
        in_project: in_project || talk_only,
        after: None,
    };
    let task = crate::make_task(&app, &input)?;
    p.lead = task.id.clone();
    let mut st = app.state.lock().unwrap();
    st.plans.push(p);
    app.save(&st)?;
    let plans = st.plans.clone();
    Ok(Step { plans, start: vec![], tasks: vec![task], gone: vec![] })
}

/// A plan in a terminal that is already there: its own agent leads, knowing what was said so far.
#[tauri::command]
pub async fn plan_attach(app: State<'_, App>, task_id: String, ask: String, skill: Skill, lang: String) -> CmdResult<Step> {
    let ask = ask.trim().to_string();
    if ask.is_empty() {
        return Err("escreva o pedido".into());
    }
    let up = bus::started_up(&app, &task_id);
    let text = {
        let mut st = app.state.lock().unwrap();
        let task = st.tasks.iter().find(|t| t.id == task_id).ok_or("tarefa não encontrada")?;
        if task.agent == Agent::Shell || task.draft.is_some() {
            return Err("esta tarefa não tem um agente aberto".into());
        }
        if st.plans.iter().any(|p| p.has(&task_id)) {
            return Err("este terminal já tem um plano".into());
        }
        let mut p = blank(task.project_id.clone(), ask, skill, task.agent, &lang);
        p.title = task.title.clone();
        p.named = true;
        p.lead = task_id.clone();
        // An agent at work is past its own first screens (trust, sign in).
        if up {
            p.heard.push(task_id.clone());
        }
        let text = p.lead_prompt();
        st.plans.push(p);
        app.save(&st)?;
        text
    };
    tell(&app, &task_id, &text);
    Ok(step(&app))
}

/// Answers the questions on screen (question id → text).
#[tauri::command]
pub async fn plan_answer(app: State<'_, App>, plan_id: String, answers: HashMap<String, String>) -> CmdResult<Step> {
    let (lead, text) = {
        let mut st = app.state.lock().unwrap();
        let p = find(&mut st, &plan_id)?;
        let text = p.answer(&answers).ok_or("falta responder uma pergunta")?;
        let lead = p.lead.clone();
        app.save(&st)?;
        (lead, text)
    };
    tell(&app, &lead, &text);
    Ok(step(&app))
}

/// The user asks something, or wants the plan changed, in their own words.
#[tauri::command]
pub async fn plan_say(app: State<'_, App>, plan_id: String, text: String) -> CmdResult<Step> {
    if text.trim().is_empty() {
        return Ok(step(&app));
    }
    let (lead, text) = {
        let mut st = app.state.lock().unwrap();
        let p = find(&mut st, &plan_id)?;
        let text = p.user_says(&text);
        let lead = p.lead.clone();
        app.save(&st)?;
        (lead, text)
    };
    tell(&app, &lead, &text);
    Ok(step(&app))
}

/// "Start": Rasante gets the go-ahead; Mergulho's tasks become cards, each with its agent.
#[tauri::command]
pub async fn plan_start(app: State<'_, App>, plan_id: String, tasks: Vec<PlanTask>, proofs: Vec<String>, answers: HashMap<String, String>, install_deps: bool) -> CmdResult<Step> {
    let mut st = app.state.lock().unwrap();
    let p = find(&mut st, &plan_id)?;
    if p.phase != Phase::Ready {
        return Err("este plano já começou, ou ainda não está pronto".into());
    }
    if p.skill == Skill::Rasante {
        let text = p.start_rasante(proofs, &answers).ok_or("falta responder uma pergunta")?;
        let lead = p.lead.clone();
        deals::plan_started(&mut st, &plan_id);
        app.save(&st)?;
        drop(st);
        tell(&app, &lead, &text);
        return Ok(step(&app));
    }
    p.set_tasks(tasks)?;
    let lead = p.lead.clone();
    let mut out = lay_cards(&mut st, &plan_id, install_deps)?;
    deals::plan_started(&mut st, &plan_id);
    // The plan's own card follows its tasks from here on, not its agent.
    if board::apply_status(&mut st, &lead, "working", now_secs()) {
        out.tasks.extend(st.tasks.iter().find(|t| t.id == lead).cloned());
    }
    app.save(&st)?;
    out.plans = st.plans.clone();
    Ok(out)
}

/// Makes the cards a plan still lacks, brings the ones not started up to date, and says which
/// can start now. A card waits for the first task that holds it back; when that one lands,
/// `landed` below points it to the next.
fn lay_cards(st: &mut AppState, plan_id: &str, install_deps: bool) -> CmdResult<Step> {
    let mut p = find(st, plan_id)?.clone();
    let project = st.projects.iter().find(|x| x.id == p.project_id).cloned().ok_or("projeto não encontrado")?;
    let base = if project.git { git::commit_of(&project.location, &project.base_branch).unwrap_or_default() } else { String::new() };
    let mut touched = HashSet::new();
    let mut out = Step::default();
    for i in 0..p.tasks.len() {
        let t = p.tasks[i].clone();
        if t.landed {
            continue;
        }
        let agent = t.agent.filter(|a| *a != Agent::Shell).unwrap_or(p.agent);
        let prompt = p.task_prompt(&t);
        let id = match t.task_id.as_ref().and_then(|id| st.tasks.iter_mut().find(|x| x.id == *id)) {
            Some(card) => {
                if card.draft.is_some() {
                    card.title = t.title.clone();
                    card.prompt = prompt;
                    card.agent = agent;
                }
                card.id.clone()
            }
            None => {
                let input = NewTask { project_id: project.id.clone(), prompt, agent, branch: None, existing_branch: false, install_deps, draft: true, in_project: false, after: None };
                let mut card = tasks::create_draft(&project, &input);
                card.title = t.title.clone();
                let id = card.id.clone();
                st.tasks.push(card);
                id
            }
        };
        p.tasks[i].agent = Some(agent);
        p.tasks[i].task_id = Some(id.clone());
        touched.insert(id);
    }
    for t in p.tasks.iter().filter(|t| !t.landed) {
        let first = p.blockers(t).find_map(|b| b.task_id.clone());
        let Some(card) = st.tasks.iter_mut().find(|x| Some(&x.id) == t.task_id.as_ref()) else { continue };
        if first.is_none() && card.draft.is_some() {
            out.start.push(card.id.clone());
        }
        // Only git tells when a task's work arrived; elsewhere the user starts the next one.
        card.after = first.filter(|_| project.git).map(|task| After { task, base: base.clone() });
    }
    out.tasks = st.tasks.iter().filter(|t| touched.contains(&t.id)).cloned().collect();
    *find(st, plan_id)? = p;
    Ok(out)
}

/// Answers what an agent found. `keep`: ask this again in the project's next plans.
#[tauri::command]
pub async fn plan_answer_finding(app: State<'_, App>, plan_id: String, answer: String, keep: bool) -> CmdResult<Step> {
    if answer.trim().is_empty() {
        return Err("falta a resposta".into());
    }
    let (by, lead, to_by, to_lead) = {
        let mut st = app.state.lock().unwrap();
        let p = find(&mut st, &plan_id)?;
        let (by, question) = p.finding.as_ref().map(|f| (f.by.clone(), f.question.text.clone())).ok_or("isso já foi respondido")?;
        let (to_by, to_lead) = p.answer_finding(&answer).ok_or("isso já foi respondido")?;
        let (lead, project_id) = (p.lead.clone(), p.project_id.clone());
        // Rasante: the one who found it is the one who leads, and there are no other tasks.
        if by == lead {
            p.finding = None;
        }
        if keep && !st.kept.iter().any(|k| k.project_id == project_id && k.text == question) {
            st.kept.push(Kept { project_id, text: question });
        }
        app.save(&st)?;
        (by, lead, to_by, to_lead)
    };
    tell(&app, &by, &to_by);
    if by != lead {
        tell(&app, &lead, &to_lead);
    }
    Ok(step(&app))
}

/// The user looked at the new list of tasks: take it, or leave the plan as it is.
#[tauri::command]
pub async fn plan_change(app: State<'_, App>, plan_id: String, apply: bool, install_deps: bool) -> CmdResult<Step> {
    let mut told: Vec<(String, String)> = Vec::new();
    let out = {
        let mut st = app.state.lock().unwrap();
        let p = find(&mut st, &plan_id)?;
        let next = p.proposal.take();
        p.finding = None;
        let (lead, before) = (p.lead.clone(), p.tasks.clone());
        let mut out = Step::default();
        match next.filter(|_| apply) {
            Some(next) => {
                p.tasks = next.clone();
                let left: Vec<String> = before.iter().filter(|o| !next.iter().any(|t| t.key == o.key)).filter_map(|o| o.task_id.clone()).collect();
                let edited: Vec<PlanTask> = next
                    .iter()
                    .filter(|t| before.iter().any(|o| o.key == t.key && (&o.title, &o.what, &o.proofs, &o.after) != (&t.title, &t.what, &t.proofs, &t.after)))
                    .cloned()
                    .collect();
                // A card that never started just goes. An agent at work is told, and its card
                // and branch stay for the user to decide.
                for id in left {
                    match st.tasks.iter().find(|t| t.id == id).map(|t| t.draft.is_some()) {
                        Some(true) => {
                            st.tasks.retain(|t| t.id != id);
                            out.gone.push(id);
                        }
                        Some(false) => told.push((id, "[Raya] The plan changed and this task left it. Stop here, leave the branch as it is and say in two lines what was done.".into())),
                        None => {}
                    }
                }
                let laid = lay_cards(&mut st, &plan_id, install_deps)?;
                deals::plan_started(&mut st, &plan_id);
                out.tasks = laid.tasks;
                out.start = laid.start;
                let p = find(&mut st, &plan_id)?.clone();
                for t in edited {
                    let Some(id) = t.task_id.clone() else { continue };
                    if t.landed || st.tasks.iter().any(|x| x.id == id && x.draft.is_some()) {
                        continue;
                    }
                    let waits: Vec<String> = p.blockers(&t).map(|b| format!("\"{}\"", b.title)).collect();
                    let wait = if waits.is_empty() { String::new() } else { format!("\n\nPause what depends on {}: you will be told when it is merged.", waits.join(", ")) };
                    let proofs = t.proofs.iter().map(|x| format!("- {x}")).collect::<Vec<_>>().join("\n");
                    told.push((id, format!("[Raya] The plan changed. Your task now: {}\n{}\n\nProve:\n{proofs}{wait}", t.title, t.what)));
                }
            }
            None => told.push((lead, "[Raya] The user kept the plan as it is. Nothing to do now.".into())),
        }
        app.save(&st)?;
        out.plans = st.plans.clone();
        out
    };
    for (id, text) in told {
        // Not worth waking an agent whose terminal is closed for.
        if app.agent_terms.lock().unwrap().contains_key(&id) {
            tell(&app, &id, &text);
        }
    }
    Ok(out)
}

/// Keeps a note of the user, only for them (`send` false) or for the agents too.
#[tauri::command]
pub async fn plan_note_add(app: State<'_, App>, plan_id: String, text: String, files: Vec<String>, send: bool) -> CmdResult<Step> {
    let id = tasks::new_id();
    {
        let mut st = app.state.lock().unwrap();
        if !find(&mut st, &plan_id)?.keep_note(id.clone(), &text, files) {
            return Err("escreva algo ou escolha um arquivo".into());
        }
        app.save(&st)?;
    }
    if send {
        give(&app, &plan_id, &id)?;
    }
    Ok(step(&app))
}

/// Gives the agents a note that was only the user's.
#[tauri::command]
pub async fn plan_note_send(app: State<'_, App>, plan_id: String, id: String) -> CmdResult<Step> {
    give(&app, &plan_id, &id)?;
    Ok(step(&app))
}

/// Said now to who is on the plan at this moment; who starts later reads it in the guide.
fn give(app: &App, plan_id: &str, id: &str) -> CmdResult<()> {
    let (who, text) = {
        let mut st = app.state.lock().unwrap();
        let p = find(&mut st, plan_id)?;
        let Some(text) = p.send_note(id) else { return Ok(()) };
        let mut who = vec![p.lead.clone()];
        if p.phase == Phase::Running {
            if p.skill == Skill::Mergulho {
                who = p.tasks.iter().filter(|t| !t.landed).filter_map(|t| t.task_id.clone()).collect();
            }
            // Agents that stopped are left alone: waking each one would spend a turn for nothing.
            who.retain(|id| app.statuses.lock().unwrap().get(id).is_some_and(|s| s == "working" || s == "waiting"));
        }
        app.save(&st)?;
        (who, text)
    };
    for id in &who {
        tell(app, id, &text);
    }
    Ok(())
}

/// Takes it out of the plan: who starts from now on does not get it.
#[tauri::command]
pub async fn plan_note_remove(app: State<'_, App>, plan_id: String, id: String) -> CmdResult<Step> {
    {
        let mut st = app.state.lock().unwrap();
        find(&mut st, &plan_id)?.context.retain(|n| n.id != id);
        app.save(&st)?;
    }
    Ok(step(&app))
}

// ---------- The skills ----------

#[derive(Serialize)]
pub struct Method {
    text: String,
    /// The user rewrote it.
    mine: bool,
}

#[tauri::command]
pub async fn method_get(app: State<'_, App>, skill: Skill, lang: String) -> CmdResult<Method> {
    let st = app.state.lock().unwrap();
    let text = st.methods.text(skill, lang == "en").to_string();
    let mine = match skill {
        Skill::Rasante => st.methods.rasante.is_some(),
        Skill::Mergulho => st.methods.mergulho.is_some(),
    };
    Ok(Method { text, mine })
}

/// Empty text: back to Raya's own.
#[tauri::command]
pub async fn method_set(app: State<'_, App>, skill: Skill, text: String) -> CmdResult<()> {
    let mut st = app.state.lock().unwrap();
    st.methods.set(skill, &text);
    app.save(&st)
}

/// The skills the user already has, on the project's side.
#[tauri::command]
pub async fn user_skills(handle: AppHandle, project_id: String) -> CmdResult<Vec<hooks::UserSkill>> {
    crate::aside(handle, move |app| {
        let project = app.state.lock().unwrap().projects.iter().find(|p| p.id == project_id).cloned().ok_or("projeto não encontrado")?;
        hooks::user_skills(&project.location).map_err(err)
    })
    .await
}

// ---------- What reached the base branch ----------

/// Marks the plan tasks whose work is in the base branch now, and tells which tasks they are
/// (by id). `list` is the project's tasks.
pub fn note_landed(app: &App, project: &Project, list: &[Task]) -> HashSet<String> {
    let open: Vec<(String, String)> = {
        let st = app.state.lock().unwrap();
        st.plans
            .iter()
            .filter(|p| p.project_id == project.id)
            .flat_map(|p| p.tasks.iter())
            .filter(|t| !t.landed && !t.base.is_empty())
            .filter_map(|t| t.task_id.clone().map(|id| (id, t.base.clone())))
            .collect()
    };
    let (repo, base) = (&project.location, project.base_branch.as_str());
    let now: HashSet<String> = open
        .into_iter()
        .filter(|(id, since)| {
            let Some(t) = list.iter().find(|t| t.id == *id && t.draft.is_none() && !t.in_project && !t.branch.is_empty()) else { return false };
            // Its commits are in the base and were not when it started; or its pull request
            // was merged (squash and rebase included) and the base moved since.
            (git::is_ancestor(repo, &t.branch, base) == Some(true) && git::is_ancestor(repo, &t.branch, since) == Some(false))
                || (t.pr.as_ref().is_some_and(|p| p.state == PrState::Merged) && git::commit_of(repo, base).is_some_and(|c| c != *since))
        })
        .map(|(id, _)| id)
        .collect();
    let mut st = app.state.lock().unwrap();
    let mut finished = Vec::new();
    for p in st.plans.iter_mut().filter(|p| p.project_id == project.id) {
        let mut news = false;
        for t in p.tasks.iter_mut().chain(p.proposal.iter_mut().flatten()).filter(|t| t.task_id.as_ref().is_some_and(|id| now.contains(id))) {
            t.landed = true;
            news = true;
        }
        if news && p.tasks.iter().all(|t| t.landed) {
            finished.push(p.lead.clone());
        }
    }
    let mut moved = Vec::new();
    for lead in finished {
        if board::apply_status(&mut st, &lead, "done", now_secs()) {
            moved.extend(st.tasks.iter().find(|t| t.id == lead).map(crate::ColumnEvent::of));
        }
    }
    if !now.is_empty() {
        let _ = app.save(&st);
    }
    let landed = st.plans.iter().flat_map(|p| p.tasks.iter()).filter(|t| t.landed).filter_map(|t| t.task_id.clone()).collect();
    drop(st);
    if !now.is_empty() {
        if let Some(h) = app.handle.lock().unwrap().as_ref() {
            emit(h);
            for ev in moved {
                let _ = h.emit("task-column", ev);
            }
        }
    }
    landed
}

/// The next task that still holds this card back in its plan.
pub fn next_wait(st: &AppState, task: &Task) -> Option<String> {
    let (p, t) = plan::plan_of(st, task)?;
    let next = p.blockers(t).filter_map(|b| b.task_id.clone()).find(|id| st.tasks.iter().any(|x| x.id == *id));
    next
}
