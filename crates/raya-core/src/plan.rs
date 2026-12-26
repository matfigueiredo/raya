//! Plans: a request becomes an interview, the interview becomes tasks, and each task gets its
//! own agent. Everything the agent shows the user (questions, tasks, a finding that changes the
//! plan) comes in as JSON through the `raya plan` command, and everything the user decides goes
//! back as a message typed into the agent's terminal. No model runs here.
//!
//! Two skills lead a plan:
//! - Mergulho: one agent interviews in the project folder (it changes nothing), then splits the
//!   work into tasks for other agents.
//! - Rasante: the agent that will do the work agrees first on what changes and how to prove it.

use crate::model::{Agent, AppState, Task};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "lowercase")]
pub enum Skill {
    Rasante,
    Mergulho,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    /// The agent reads the code and asks.
    #[default]
    Talking,
    /// Everything is on the table: the user checks it and says "start".
    Ready,
    Running,
}

/// Something the agent knows or assumed, and where it comes from.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(from = "FactIn")]
pub struct Fact {
    pub text: String,
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(from = "ChoiceIn")]
pub struct Choice {
    pub text: String,
    pub note: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Question {
    #[serde(default)]
    pub id: String,
    #[serde(alias = "question")]
    pub text: String,
    #[serde(default)]
    pub options: Vec<Choice>,
    /// Index of the option the agent would pick.
    #[serde(default)]
    pub recommended: Option<usize>,
    #[serde(default)]
    pub answer: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct PlanTask {
    /// Short name the agent gives it; stays the same while the plan changes.
    pub key: String,
    pub title: String,
    #[serde(default)]
    pub what: String,
    #[serde(default)]
    pub proofs: Vec<String>,
    /// Keys of the tasks that must reach the base branch first.
    #[serde(default)]
    pub after: Vec<String>,
    #[serde(default)]
    pub agent: Option<Agent>,
    /// The task made from it, once the plan started.
    #[serde(default)]
    pub task_id: Option<String>,
    /// The base branch's commit when that task started.
    #[serde(default)]
    pub base: String,
    /// Its work is in the base branch.
    #[serde(default)]
    pub landed: bool,
    /// The last thing its agent said at the end of a turn, as Markdown.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub report: String,
}

/// One message between the user and the agent that leads the plan. The agent's are Markdown.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Said {
    pub user: bool,
    pub text: String,
}

/// Something found on the way that may change the plan.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Finding {
    /// The task whose agent found it.
    pub by: String,
    pub found: String,
    pub question: Question,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Plan {
    pub id: String,
    pub project_id: String,
    pub title: String,
    /// What the user asked, in their own words.
    pub ask: String,
    pub skill: Skill,
    /// "pt" or "en": the window's language, for the skill's text. The agent writes in the
    /// language of the request, and in this one only when the request shows none.
    pub lang: String,
    /// The agent the new tasks get unless the user picks another.
    pub agent: Agent,
    /// The task whose agent interviews (Rasante: the task that does the work too).
    pub lead: String,
    #[serde(default)]
    pub phase: Phase,
    pub created_at: u64,
    #[serde(default)]
    pub known: Vec<Fact>,
    #[serde(default)]
    pub assumed: Vec<Fact>,
    /// Still to decide, not asked yet.
    #[serde(default)]
    pub open: Vec<Fact>,
    /// Every question so far, in order. Without an answer: on the user's screen now.
    #[serde(default)]
    pub questions: Vec<Question>,
    /// Rasante: what will change, how it is proved, what is left out.
    #[serde(default)]
    pub change: String,
    #[serde(default)]
    pub proofs: Vec<String>,
    /// The project's test commands: starting the plan lets Raya run them.
    #[serde(default)]
    pub tests: Vec<String>,
    #[serde(default)]
    pub out: Vec<Fact>,
    /// Mergulho: the tasks, each for one agent.
    #[serde(default)]
    pub tasks: Vec<PlanTask>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finding: Option<Finding>,
    /// A new list of tasks for a plan already running: applied only when the user says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proposal: Option<Vec<PlanTask>>,
    /// What the user wrote besides the request: for the agents, or only for themselves.
    #[serde(default)]
    pub context: Vec<Note>,
    /// 0.9.0 kept a single private note here (see `tidy`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub notes: String,
    /// The tasks whose agent already ran `raya plan`: it got past its own first screens.
    #[serde(default)]
    pub heard: Vec<String>,
    /// Started in a terminal that already had a name: the agent does not change it.
    #[serde(default)]
    pub named: bool,
    /// What was said on the plan's screen after the request, in order.
    #[serde(default)]
    pub talk: Vec<Said>,
    /// Rasante: how much of `talk` came before the user said to start.
    #[serde(default)]
    pub before: usize,
    /// The tasks whose agent showed something in this turn: its closing words only repeat it.
    #[serde(skip)]
    pub showed: Vec<String>,
}

/// One note of the user: words, files, or both.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Note {
    pub id: String,
    pub text: String,
    /// Paths as the project's programs see them.
    pub files: Vec<String>,
    /// Only for the user: no agent gets it.
    pub private: bool,
}

impl Note {
    fn say(&self) -> String {
        let mut out: Vec<String> = Vec::new();
        if !self.text.trim().is_empty() {
            out.push(self.text.trim().to_string());
        }
        out.extend(self.files.iter().map(|f| format!("File: {f}")));
        out.join("\n  ")
    }
}

/// A question that was missing from an interview: asked in the project's next plans.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Kept {
    pub project_id: String,
    pub text: String,
}

// ---------- What the agent sends ----------
// Written by a model: texts stand in for objects, and what is optional may be missing.

#[derive(Deserialize)]
#[serde(untagged)]
enum FactIn {
    Text(String),
    Full {
        text: String,
        #[serde(default)]
        source: String,
    },
}

impl From<FactIn> for Fact {
    fn from(f: FactIn) -> Self {
        match f {
            FactIn::Text(text) => Fact { text, source: String::new() },
            FactIn::Full { text, source } => Fact { text, source },
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum ChoiceIn {
    Text(String),
    Full {
        text: String,
        #[serde(default)]
        note: String,
    },
}

impl From<ChoiceIn> for Choice {
    fn from(c: ChoiceIn) -> Self {
        match c {
            ChoiceIn::Text(text) => Choice { text, note: String::new() },
            ChoiceIn::Full { text, note } => Choice { text, note },
        }
    }
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct AskIn {
    title: String,
    known: Option<Vec<Fact>>,
    assumed: Option<Vec<Fact>>,
    open: Option<Vec<Fact>>,
    questions: Vec<Question>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct AgreeIn {
    title: String,
    change: String,
    proofs: Vec<String>,
    tests: Vec<String>,
    out: Vec<Fact>,
    known: Option<Vec<Fact>>,
    questions: Vec<Question>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct TasksIn {
    title: String,
    tests: Vec<String>,
    tasks: Vec<PlanTask>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct FoundIn {
    found: String,
    question: String,
    options: Vec<Choice>,
    recommended: Option<usize>,
}

/// What the agent gets back after showing something to the user.
const SHOWN: &str = "Shown to the user in Raya. End your turn now: what they decide arrives here as a message.";
const MAX_QUESTIONS: usize = 8;
const MAX_TASKS: usize = 20;
/// Kept of a plan's conversation: the state file is written whole at every change.
const MAX_TALK: usize = 60;
const MAX_SAID: usize = 20_000;

pub(crate) fn read<T: for<'a> Deserialize<'a>>(json: &str) -> Result<T, String> {
    // A code fence around the JSON is a common slip.
    let text = json.trim().trim_start_matches('\u{feff}').trim_start_matches("```json").trim_matches('`').trim();
    if text.is_empty() {
        return Err("No JSON came in. Send it on standard input or with --file <path>.".into());
    }
    serde_json::from_str(text).map_err(|e| format!("That JSON could not be read: {e}. Run `raya plan guide` for the format."))
}

impl Plan {
    /// Questions on the user's screen now.
    pub fn pending(&self) -> impl Iterator<Item = &Question> {
        self.questions.iter().filter(|q| q.answer.is_none())
    }

    /// Whether this task's agent stopped because the user has something to decide.
    pub fn waits_user(&self, task_id: &str) -> bool {
        if let Some(f) = &self.finding {
            if f.by == task_id && f.question.answer.is_none() {
                return true;
            }
        }
        self.lead == task_id && (self.phase == Phase::Ready || self.proposal.is_some() || self.pending().next().is_some())
    }

    /// The interviewer of a plan under way, with nothing to ask: its agent is idle on purpose.
    pub fn rests(&self, task_id: &str) -> bool {
        self.lead == task_id && self.skill == Skill::Mergulho && self.phase == Phase::Running && !self.waits_user(task_id)
    }

    pub fn task_of(&self, task_id: &str) -> Option<&PlanTask> {
        self.tasks.iter().find(|t| t.task_id.as_deref() == Some(task_id))
    }

    /// Its agent has not been heard from: it may be asking for something in its terminal
    /// (to trust the folder, to sign in), or not be installed.
    pub fn unheard(&self, task_id: &str) -> bool {
        self.has(task_id) && !self.heard.iter().any(|t| t == task_id)
    }

    pub fn has(&self, task_id: &str) -> bool {
        self.lead == task_id || self.task_of(task_id).is_some()
    }

    fn set_title(&mut self, title: &str) {
        let title: String = title.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
        if !title.is_empty() && !self.named {
            self.title = title;
        }
    }

    /// Adds a round of questions. An unanswered one from before gives way to the new round.
    fn add_questions(&mut self, asked: Vec<Question>) -> Result<(), String> {
        if asked.len() > MAX_QUESTIONS {
            return Err(format!("Too many questions at once ({}). At most {MAX_QUESTIONS} per round: keep the ones that change what will be built.", asked.len()));
        }
        self.questions.retain(|q| q.answer.is_some());
        for mut q in asked {
            q.text = q.text.trim().to_string();
            if q.text.is_empty() {
                continue;
            }
            q.id = format!("q{}", self.questions.len() + 1);
            q.answer = None;
            q.options.retain(|o| !o.text.trim().is_empty());
            q.recommended = q.recommended.filter(|r| *r < q.options.len());
            self.questions.push(q);
        }
        Ok(())
    }

    fn set_facts(&mut self, known: Option<Vec<Fact>>, assumed: Option<Vec<Fact>>, open: Option<Vec<Fact>>) {
        if let Some(k) = known {
            self.known = k;
        }
        if let Some(a) = assumed {
            self.assumed = a;
        }
        if let Some(o) = open {
            self.open = o;
        }
    }

    fn add_said(&mut self, user: bool, text: &str) {
        self.talk.push(Said { user, text: text.trim().chars().take(MAX_SAID).collect() });
        let extra = self.talk.len().saturating_sub(MAX_TALK);
        self.talk.drain(..extra);
        self.before = self.before.saturating_sub(extra);
    }

    /// What an agent said to the user at the end of a turn. True when there is something new to
    /// show: closing words after a command that showed something are left out.
    pub fn turn_ended(&mut self, task_id: &str, text: &str) -> bool {
        let showed = self.showed.iter().any(|t| t == task_id);
        self.showed.retain(|t| t != task_id);
        if showed || text.trim().is_empty() || !self.has(task_id) {
            return false;
        }
        if self.lead == task_id {
            self.add_said(false, text);
        } else {
            // In a new list waiting for the user's yes too: it takes the place of this one.
            for t in self.tasks.iter_mut().chain(self.proposal.iter_mut().flatten()).filter(|t| t.task_id.as_deref() == Some(task_id)) {
                t.report = text.trim().chars().take(MAX_SAID).collect();
            }
        }
        true
    }

    /// A `raya plan <op>` from the agent of `task_id`. The text goes back to the agent; Err
    /// tells it what to fix.
    pub fn receive(&mut self, task_id: &str, op: &str, json: &str) -> Result<String, String> {
        // For the agents whose final message Raya cannot read: words, not JSON.
        if op == "answer" {
            self.showed.retain(|t| t != task_id);
            if !self.turn_ended(task_id, json) {
                return Err("Nothing came in. Send the text on standard input or with --file <path>.".into());
            }
            self.showed.push(task_id.to_string());
            return Ok(SHOWN.into());
        }
        let done = self.receive_json(task_id, op, json);
        if done.is_ok() && !self.showed.iter().any(|t| t == task_id) {
            self.showed.push(task_id.to_string());
        }
        done
    }

    fn receive_json(&mut self, task_id: &str, op: &str, json: &str) -> Result<String, String> {
        let lead = self.lead == task_id;
        match op {
            "ask" | "agree" | "tasks" | "keep" if !lead => {
                Err("Only the agent leading this plan can do that. To report something that changes the plan, use `raya plan found`.".into())
            }
            "ask" => {
                let a: AskIn = read(json)?;
                if self.skill == Skill::Rasante && self.phase == Phase::Running {
                    return Err("This plan already started. Ask in the terminal, or use `raya plan found` if the plan has to change.".into());
                }
                if a.questions.iter().all(|q| q.text.trim().is_empty()) {
                    return Err("No question came in. With nothing left to decide, go on to the next step of the guide.".into());
                }
                self.add_questions(a.questions)?;
                self.set_title(&a.title);
                self.set_facts(a.known, a.assumed, a.open);
                if self.phase == Phase::Ready {
                    self.phase = Phase::Talking;
                }
                Ok(SHOWN.into())
            }
            "agree" => {
                if self.skill != Skill::Rasante {
                    return Err("`agree` is for Rasante. In Mergulho, use `raya plan tasks`.".into());
                }
                if self.phase == Phase::Running {
                    return Err("The user already said to start. Go on with the work.".into());
                }
                let a: AgreeIn = read(json)?;
                if a.change.trim().is_empty() || a.proofs.iter().all(|p| p.trim().is_empty()) {
                    return Err("Both \"change\" and at least one of \"proofs\" are needed.".into());
                }
                self.add_questions(a.questions)?;
                self.set_title(&a.title);
                self.set_facts(a.known, None, None);
                self.change = a.change.trim().to_string();
                self.proofs = clean(a.proofs);
                self.tests = commands(a.tests);
                self.out = a.out;
                self.phase = Phase::Ready;
                Ok(SHOWN.into())
            }
            "tasks" => {
                if self.skill != Skill::Mergulho {
                    return Err("`tasks` is for Mergulho. In Rasante, use `raya plan agree`.".into());
                }
                let t: TasksIn = read(json)?;
                let list = check_tasks(t.tasks)?;
                self.set_title(&t.title);
                if self.phase == Phase::Running {
                    let list = self.carry_over(list);
                    if list == self.tasks {
                        return Err("That list is the same as today's. If nothing changes, use `raya plan keep`.".into());
                    }
                    self.proposal = Some(list);
                } else {
                    // Questions left open are given up: the tasks say how the agent sees them.
                    self.questions.retain(|q| q.answer.is_some());
                    self.tests = commands(t.tests);
                    self.tasks = list;
                    self.phase = Phase::Ready;
                }
                Ok(SHOWN.into())
            }
            "keep" => {
                self.finding = None;
                self.proposal = None;
                Ok("The plan stays as it is.".into())
            }
            "found" => {
                if self.phase != Phase::Running {
                    return Err("The plan has not started yet: use `raya plan ask`.".into());
                }
                if self.finding.is_some() || self.proposal.is_some() {
                    return Err("Another finding is already waiting for the user. Go on with what does not depend on yours and try again later.".into());
                }
                let f: FoundIn = read(json)?;
                if f.found.trim().is_empty() || f.question.trim().is_empty() {
                    return Err("Both \"found\" and \"question\" are needed.".into());
                }
                let mut question = Question { id: "found".into(), text: f.question.trim().to_string(), options: f.options, recommended: f.recommended, answer: None };
                question.options.retain(|o| !o.text.trim().is_empty());
                question.recommended = question.recommended.filter(|r| *r < question.options.len());
                self.finding = Some(Finding { by: task_id.to_string(), found: f.found.trim().to_string(), question });
                Ok(SHOWN.into())
            }
            _ => Err(format!("Unknown command: raya plan {op}. Run `raya plan guide`.")),
        }
    }

    /// A new list of tasks for a running plan: the ones that stay keep the task made for them.
    fn carry_over(&self, mut list: Vec<PlanTask>) -> Vec<PlanTask> {
        for t in list.iter_mut() {
            if let Some(old) = self.tasks.iter().find(|o| o.key == t.key) {
                t.task_id = old.task_id.clone();
                t.base = old.base.clone();
                t.landed = old.landed;
                t.report = old.report.clone();
                t.agent = t.agent.or(old.agent);
            }
        }
        // Work already in the base branch does not leave the plan.
        for old in self.tasks.iter().filter(|o| o.landed) {
            if !list.iter().any(|t| t.key == old.key) {
                list.insert(0, old.clone());
            }
        }
        list
    }

    /// Notes the answers (question id → text). Returns the message for the agent, or None when
    /// a question is still without one.
    pub fn answer(&mut self, answers: &HashMap<String, String>) -> Option<String> {
        let said = self.note_answers(answers)?;
        if said.is_empty() {
            return None;
        }
        let next = match self.skill {
            Skill::Mergulho => "If other decisions opened, ask the next round with `raya plan ask`. If none is left, show the tasks with `raya plan tasks`.",
            Skill::Rasante => "Show the agreement again with `raya plan agree`, now with these answers in it.",
        };
        Some(format!("[Raya] The user answered:\n{said}\n\n{next}"))
    }

    fn note_answers(&mut self, answers: &HashMap<String, String>) -> Option<String> {
        if self.pending().any(|q| answers.get(&q.id).is_none_or(|a| a.trim().is_empty())) {
            return None;
        }
        let mut said = Vec::new();
        for q in self.questions.iter_mut().filter(|q| q.answer.is_none()) {
            let a = answers[&q.id].trim().to_string();
            said.push(format!("- {}\n  → {a}", q.text));
            q.answer = Some(a);
        }
        Some(said.join("\n"))
    }

    /// Rasante: the user agreed (with their edits). The message that lets the agent start.
    pub fn start_rasante(&mut self, proofs: Vec<String>, answers: &HashMap<String, String>) -> Option<String> {
        let said = self.note_answers(answers)?;
        self.proofs = clean(proofs);
        self.phase = Phase::Running;
        self.before = self.talk.len();
        let answers = if said.is_empty() { String::new() } else { format!("\n\nAnswers:\n{said}") };
        Some(format!("[Raya] The user agreed: start now, from step 3 of the skill.\n\nProve exactly these situations:\n{}{answers}", bullets(&self.proofs)))
    }

    /// Mergulho: the tasks to make, with the user's edits. Checked like the agent's own.
    pub fn set_tasks(&mut self, tasks: Vec<PlanTask>) -> Result<(), String> {
        self.tasks = check_tasks(tasks)?;
        self.phase = Phase::Running;
        Ok(())
    }

    /// The first message of the agent that gets this task: everything it needs, with nothing to
    /// look up. `raya plan guide` gives it the method.
    pub fn task_prompt(&self, t: &PlanTask) -> String {
        let en = self.lang == "en";
        let mut out = vec![t.title.clone()];
        if !t.what.trim().is_empty() {
            out.push(t.what.trim().to_string());
        }
        if !t.proofs.is_empty() {
            out.push(format!("{}\n{}", if en { "Prove these situations:" } else { "Prove estas situações:" }, bullets(&t.proofs)));
        }
        let decided: Vec<String> = self.questions.iter().filter_map(|q| q.answer.as_ref().map(|a| format!("- {} → {a}", q.text))).collect();
        if !decided.is_empty() {
            out.push(format!("{}\n{}", if en { "Decided for the whole plan:" } else { "Decidido para o plano todo:" }, decided.join("\n")));
        }
        out.push(if en {
            format!("This is one task of the plan \"{}\". Run `raya plan guide` before anything else and follow it.", self.title)
        } else {
            format!("Esta é uma tarefa do plano \"{}\". Antes de tudo, rode `raya plan guide` e siga.", self.title)
        });
        out.join("\n\n")
    }

    /// The first message of the agent that leads the plan.
    pub fn lead_prompt(&self) -> String {
        let name = match self.skill {
            Skill::Mergulho => "Mergulho",
            Skill::Rasante => "Rasante",
        };
        if self.lang == "en" {
            format!("{}\n\nUse Raya's {name} skill. Before anything else, run `raya plan guide` and follow it.", self.ask)
        } else {
            format!("{}\n\nUse a skill {name} do Raya. Antes de tudo, rode `raya plan guide` e siga.", self.ask)
        }
    }

    /// The tasks that still hold `t` back: not in the base branch yet.
    pub fn blockers<'a>(&'a self, t: &'a PlanTask) -> impl Iterator<Item = &'a PlanTask> {
        self.tasks.iter().filter(|o| !o.landed && t.after.contains(&o.key))
    }

    /// Answers what an agent found: the message for whoever found it, and the one for the lead
    /// (who says whether the tasks change).
    pub fn answer_finding(&mut self, answer: &str) -> Option<(String, String)> {
        let title = {
            let by = &self.finding.as_ref()?.by;
            self.task_of(by).map(|t| t.title.clone()).unwrap_or_else(|| self.title.clone())
        };
        let f = self.finding.as_mut()?;
        f.question.answer = Some(answer.trim().to_string());
        let said = format!("{}\n→ {}", f.question.text, answer.trim());
        let list = serde_json::to_string(&self.brief()).unwrap_or_default();
        Some((
            format!("[Raya] The user decided:\n{said}\n\nGo on with that. If the plan's tasks change because of it, you will be told."),
            format!(
                "[Raya] While working on \"{title}\", an agent found: {}\n\nThe user decided:\n{said}\n\nToday's tasks: {list}\n\nIf the tasks have to change, propose the whole new list with `raya plan tasks` (same key for the ones that stay; you may ask with `raya plan ask` first). If they stay as they are, run `raya plan keep`.",
                self.finding.as_ref()?.found
            ),
        ))
    }

    /// The user asks or wants something, in their own words. Returns the message for the agent.
    pub fn user_says(&mut self, text: &str) -> String {
        let text = text.trim();
        self.add_said(true, text);
        const ONLY_ASKS: &str = "If it only asks something, answer it and change nothing.";
        if self.skill == Skill::Rasante {
            return match self.phase {
                Phase::Running => format!("[Raya] The user says: {text}\n\n{ONLY_ASKS} If it changes what was agreed, that is their yes: do it and prove it the same way."),
                _ => format!("[Raya] The user says: {text}\n\n{ONLY_ASKS} If it asks for a change, show the agreement with `raya plan agree`, with this in it, and wait."),
            };
        }
        match self.phase {
            Phase::Talking => format!("[Raya] The user says: {text}\n\n{ONLY_ASKS} If it asks for a change or changes the questions, go on from step 1 of the skill: `raya plan ask`, or `raya plan tasks` with nothing left to decide."),
            _ => format!(
                "[Raya] The user says about the plan: {text}\n\n{ONLY_ASKS} If it changes the plan: today's tasks are {}\n\nAsk with `raya plan ask` only if something is left to decide. Then show the whole new list with `raya plan tasks` (same key for the ones that stay).",
                serde_json::to_string(&self.brief()).unwrap_or_default()
            ),
        }
    }

    /// A plan saved by 0.9.0: its note becomes one of the user's own.
    pub fn tidy(&mut self) {
        let text = std::mem::take(&mut self.notes);
        self.keep_note("n0".into(), &text, vec![]);
    }

    /// Keeps a note, for the user only until it is sent. False when there is nothing in it.
    pub fn keep_note(&mut self, id: String, text: &str, files: Vec<String>) -> bool {
        let note = Note { id, text: text.trim().to_string(), files: clean(files), private: true };
        let any = !note.text.is_empty() || !note.files.is_empty();
        if any {
            self.context.push(note);
        }
        any
    }

    /// Gives a note to the agents. Returns the message for whoever is on the plan now; the
    /// others read it in `raya plan guide`.
    pub fn send_note(&mut self, id: &str) -> Option<String> {
        let note = self.context.iter_mut().find(|n| n.id == id && n.private)?;
        note.private = false;
        let said = note.say();
        let then = match (self.phase, self.skill) {
            (Phase::Running, _) => "If it matters to what you are doing, take it in; otherwise go on.",
            (Phase::Ready, Skill::Rasante) => "Take it in. If it changes what was agreed, show the agreement again with `raya plan agree`.",
            (Phase::Ready, Skill::Mergulho) => "Take it in. If it changes the tasks, show the whole list again with `raya plan tasks`.",
            (Phase::Talking, _) => "Take it in. If it changes the questions on screen, ask the round again with `raya plan ask`.",
        };
        Some(format!("[Raya] The user adds context to the plan:\n{said}\n\n{then}"))
    }

    /// The tasks as the agent wrote them, without what Raya keeps for itself.
    fn brief(&self) -> Vec<serde_json::Value> {
        self.tasks
            .iter()
            .map(|t| serde_json::json!({ "key": t.key, "title": t.title, "what": t.what, "proofs": t.proofs, "after": t.after, "state": if t.landed { "merged" } else { "open" } }))
            .collect()
    }

    /// What `raya plan guide` prints: the method, where this plan is, and how to show things.
    /// `reads`: Raya gets this agent's final message by itself.
    pub fn guide(&self, task_id: &str, method: &Methods, kept: &[Kept], reads: bool) -> String {
        let en = self.lang == "en";
        let lead = self.lead == task_id;
        let mut out = Vec::new();
        let worker = !lead;
        // A worker of a big plan follows Rasante from step 3: the agreement is already made.
        out.push(method.text(if worker { Skill::Rasante } else { self.skill }, en).trim().to_string());
        out.push("---\n\n# How this works in Raya".into());
        out.push(format!("Write to the user in the language of their own request, under \"The user asked\" below, even though this guide and Raya's messages may be in another one. That goes for every text in the JSON and for the final report. Only if the request does not show a language, use {}.\n\nEverything you write in the JSON is read by them, on a screen: plain words, short, no file dumps.", if en { "English" } else { "Brazilian Portuguese" }));
        if worker {
            out.push("You have one task of a bigger plan, and the user already agreed to it: skip steps 1's questions and step 2 of the skill, and start from step 3. Commit your work in your branch when it is proven; the user merges it.".into());
            out.push(FOUND_HELP.into());
        } else {
            out.push("You show things with the commands below, not by asking in the terminal. After each one, end your turn: the answer arrives as a message.".into());
            out.push("If the request only asks something, with nothing to build or change, just answer it: no agreement, no questions, no tasks, no file changed. The user may ask more, or then ask for a change: that is when the skill's steps start.".into());
            out.push(match self.skill {
                Skill::Mergulho => format!("{ASK_HELP}\n\n{TASKS_HELP}\n\nDo not change any file, create branches or start the work yourself: other agents do each task."),
                Skill::Rasante => format!("{AGREE_HELP}\n\nWait for the message saying the user agreed before changing any file. If the work turns out to need Mergulho, say so in \"change\".\n\n{FOUND_HELP}"),
            });
            let mine: Vec<&str> = kept.iter().filter(|k| k.project_id == self.project_id).map(|k| k.text.as_str()).collect();
            if !mine.is_empty() {
                out.push(format!("Questions that were missing in this project's earlier plans. Ask them again when they apply:\n{}", bullets(&mine)));
            }
        }
        out.push(if reads { SAY_HELP.into() } else { format!("{SAY_HELP_SEND}\n\n{ANSWER_HELP}") });
        out.push(STDIN_HELP.into());
        out.push(format!("# This plan\n\nThe user asked:\n{}", self.ask));
        let list: Vec<String> = self.context.iter().filter(|n| !n.private).map(Note::say).collect();
        if !list.is_empty() {
            out.push(format!("Context the user gave (read the files that matter to your part):\n{}", bullets(&list)));
        }
        let decided: Vec<String> = self.questions.iter().filter_map(|q| q.answer.as_ref().map(|a| format!("{} → {a}", q.text))).collect();
        if !decided.is_empty() {
            out.push(format!("Already decided:\n{}", bullets(&decided)));
        }
        if lead && self.skill == Skill::Rasante && self.phase == Phase::Running {
            out.push(format!("The user already agreed. Change: {}\nProve:\n{}", self.change, bullets(&self.proofs)));
        }
        if lead && !self.tasks.is_empty() {
            out.push(format!("Tasks today: {}", serde_json::to_string(&self.brief()).unwrap_or_default()));
        }
        if let Some(t) = self.task_of(task_id) {
            let proofs = if t.proofs.is_empty() { String::new() } else { format!("\nProve:\n{}", bullets(&t.proofs)) };
            out.push(format!("Your task: {}\n{}{proofs}", t.title, t.what));
        }
        out.join("\n\n")
    }
}

const ASK_HELP: &str = r#"**A round of questions**

raya plan ask <<'EOF'
{
  "title": "short name of the plan",
  "known": [{"text": "The order already stores a discount", "source": "src/api/orders.ts"}],
  "assumed": [{"text": "Any customer can use a coupon", "source": "why you assumed it"}],
  "open": [{"text": "Coupons on instalments", "source": "depends on the shipping answer"}],
  "questions": [
    {"text": "One question?", "options": [{"text": "First answer", "note": "what it implies"}, {"text": "Second answer"}], "recommended": 0}
  ]
}
EOF

"recommended" is the position of the option you recommend, counting from 0, or null. The screen always adds a field for the user to write their own answer: do not add an "other" option.
If the user leaves the rest to you, decide it and say what you decided in the "what" of the tasks."#;

const TASKS_HELP: &str = r#"**The tasks**, once no decision is open

raya plan tasks <<'EOF'
{
  "title": "short name of the plan",
  "tasks": [
    {"key": "apply", "title": "Apply a coupon and see the total drop", "what": "what this agent has to do, self-contained", "proofs": ["I type a valid coupon: the total drops"], "after": []},
    {"key": "refuse", "title": "Refuse a coupon, saying why", "what": "...", "proofs": ["..."], "after": ["apply"]}
  ],
  "tests": ["npx vitest run"]
}
EOF

"tests" is the command that runs the project's tests, without picking one: Raya runs it itself to see each proof, and the user allows it by starting. More than one only if the project has more than one. Empty if there is none.
"after" lists the keys that must be merged first. Use it only for a real dependency: the others run at the same time.
Every task starts one more agent: send the fewest that solve it. One is fine."#;

const AGREE_HELP: &str = r#"**The agreement** (step 2 of the skill)

raya plan agree <<'EOF'
{
  "title": "short name of the change",
  "change": "what will change, for whoever uses it",
  "proofs": ["I do this: that happens"],
  "tests": ["npx vitest run"],
  "out": [{"text": "what is left out", "source": "why"}],
  "known": [{"text": "what you found", "source": "src/file.ts"}],
  "questions": [{"text": "One question?", "options": [{"text": "First answer", "note": "what it implies"}, {"text": "Second answer"}], "recommended": 0}]
}
EOF

"tests" is the command that runs the project's tests, without picking one: Raya runs it itself to see each proof, and the user allows it by starting. More than one only if the project has more than one. Empty if there is none.
"questions" is often empty. "recommended" counts from 0, or is null. The screen always adds a field for the user to write their own answer.
If the user asks for a change, show the agreement again with `raya plan agree`."#;

const FOUND_HELP: &str = r#"**If you find something that changes the plan**, stop the part it affects and tell the user:

raya plan found <<'EOF'
{"found": "what you found, in one or two sentences", "question": "what the user has to decide?", "options": [{"text": "First answer", "note": "what it implies"}, {"text": "Second answer"}], "recommended": 0}
EOF

Only for what changes the agreement or another task. Everything else, solve or mention at the end."#;

const STDIN_HELP: &str = "The `raya plan` commands read JSON on standard input. In PowerShell, write the JSON to a UTF-8 file outside the project and add `--file <path>` to the command instead. If a sandbox hides the home folder, run `raya` outside it. The texts in the JSON are shown as they are, without Markdown.";

/// Where the user reads the agent: on the plan's screen, not in the terminal.
const SAY_HELP: &str = "The user reads you on the plan's screen, not in the terminal. When you answer a question or finish the work, your final message of the turn is shown there: make it complete by itself, in simple Markdown (headings, lists, `code`), without tables.";
const SAY_HELP_SEND: &str = "The user reads you on the plan's screen, not in the terminal. When you answer a question or finish the work, send that text with `raya plan answer`: complete by itself, in simple Markdown (headings, lists, `code`), without tables. Then end your turn.";
const ANSWER_HELP: &str = "raya plan answer <<'EOF'\nyour answer or final report\nEOF";

/// The two skills' texts: Raya's own, unless the user rewrote one.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Methods {
    pub rasante: Option<String>,
    pub mergulho: Option<String>,
}

impl Methods {
    pub fn text(&self, skill: Skill, en: bool) -> &str {
        let mine = match skill {
            Skill::Rasante => &self.rasante,
            Skill::Mergulho => &self.mergulho,
        };
        match mine {
            Some(t) => t,
            None => original(skill, en),
        }
    }

    /// Empty, or the same as Raya's: back to Raya's own text.
    pub fn set(&mut self, skill: Skill, text: &str) {
        let same = [true, false].iter().any(|en| original(skill, *en).trim() == text.trim());
        let value = (!text.trim().is_empty() && !same).then(|| text.to_string());
        match skill {
            Skill::Rasante => self.rasante = value,
            Skill::Mergulho => self.mergulho = value,
        }
    }
}

pub fn original(skill: Skill, en: bool) -> &'static str {
    match (skill, en) {
        (Skill::Rasante, false) => include_str!("skills/rasante.pt.md"),
        (Skill::Rasante, true) => include_str!("skills/rasante.en.md"),
        (Skill::Mergulho, false) => include_str!("skills/mergulho.pt.md"),
        (Skill::Mergulho, true) => include_str!("skills/mergulho.en.md"),
    }
}

fn clean(list: Vec<String>) -> Vec<String> {
    list.into_iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

fn commands(list: Vec<String>) -> Vec<String> {
    clean(list.iter().map(|t| crate::deals::one_line(t)).collect())
}

fn bullets<S: AsRef<str>>(list: &[S]) -> String {
    list.iter().map(|s| format!("- {}", s.as_ref())).collect::<Vec<_>>().join("\n")
}

/// A list of tasks that can run: named, unique, with dependencies that exist and never go in
/// a circle.
pub fn check_tasks(tasks: Vec<PlanTask>) -> Result<Vec<PlanTask>, String> {
    let mut list = Vec::new();
    for mut t in tasks {
        t.title = t.title.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(120).collect();
        t.key = if t.key.trim().is_empty() { format!("t{}", list.len() + 1) } else { t.key.trim().to_string() };
        if t.title.is_empty() {
            return Err(format!("The task \"{}\" has no title.", t.key));
        }
        t.proofs = clean(t.proofs);
        t.after = clean(t.after);
        list.push(t);
    }
    if list.is_empty() {
        return Err("No task came in.".into());
    }
    if list.len() > MAX_TASKS {
        return Err(format!("Too many tasks ({}). At most {MAX_TASKS}: join the ones that only make sense together.", list.len()));
    }
    let keys: HashSet<String> = list.iter().map(|t| t.key.clone()).collect();
    if keys.len() != list.len() {
        return Err("Two tasks have the same key.".into());
    }
    for t in &list {
        if let Some(gone) = t.after.iter().find(|a| !keys.contains(*a)) {
            return Err(format!("\"{}\" waits for \"{gone}\", which is not in the list.", t.key));
        }
    }
    let mut placed: HashSet<&str> = HashSet::new();
    while placed.len() < list.len() {
        let next: Vec<&str> = list.iter().filter(|t| !placed.contains(t.key.as_str()) && t.after.iter().all(|a| placed.contains(a.as_str()))).map(|t| t.key.as_str()).collect();
        if next.is_empty() {
            return Err("Some tasks wait for each other in a circle.".into());
        }
        placed.extend(next);
    }
    Ok(list)
}

/// Whether the agent of this task stopped for the user to decide something in its plan.
pub fn waits_user(state: &AppState, task_id: &str) -> bool {
    state.plans.iter().any(|p| p.waits_user(task_id))
}

/// Forgets a deleted task: a plan goes with its lead, and a task of a plan loses its link.
pub fn forget_task(state: &mut AppState, task_id: &str) {
    state.plans.retain(|p| p.lead != task_id);
    for p in &mut state.plans {
        for t in p.tasks.iter_mut().chain(p.proposal.iter_mut().flatten()) {
            if t.task_id.as_deref() == Some(task_id) {
                t.task_id = None;
            }
        }
        if p.finding.as_ref().is_some_and(|f| f.by == task_id) {
            p.finding = None;
        }
    }
}

/// The plan (if any) this task belongs to and its place in it.
pub fn plan_of<'a>(state: &'a AppState, task: &Task) -> Option<(&'a Plan, &'a PlanTask)> {
    state.plans.iter().find_map(|p| p.task_of(&task.id).map(|t| (p, t)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(skill: Skill) -> Plan {
        serde_json::from_value(serde_json::json!({ "id": "p1", "project_id": "shop", "title": "Cupom", "ask": "quero cupom", "skill": skill, "lang": "pt", "agent": "claude", "lead": "lead", "created_at": 1 })).unwrap()
    }
    fn answers(list: &[(&str, &str)]) -> HashMap<String, String> {
        list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
    }
    #[test]
    fn context_reaches_who_is_on_it_and_who_comes_later() {
        let mut p = plan(Skill::Mergulho);
        p.notes = "de antes".into();
        p.tidy();
        assert!(!p.keep_note("n9".into(), "  ", vec![" ".into()]));
        assert!(p.keep_note("n1".into(), " Só no Pix ", vec!["/home/me/tela.png".into()]));
        assert!(!p.guide("lead", &Methods::default(), &[], true).contains("Só no Pix"), "a note is the user's own until sent");
        let said = p.send_note("n1").unwrap();
        assert!(p.send_note("n1").is_none(), "sent once");
        assert!(said.contains("Só no Pix") && said.contains("File: /home/me/tela.png") && said.contains("raya plan ask"));
        assert!(p.notes.is_empty() && p.context[0].private);
        p.receive("lead", "tasks", TASKS).unwrap();
        p.tasks[0].task_id = Some("ta".into());
        for who in ["lead", "ta"] {
            let guide = p.guide(who, &Methods::default(), &[], true);
            assert!(guide.contains("Só no Pix") && guide.contains("/home/me/tela.png") && !guide.contains("de antes"));
        }
        p.context.clear();
        assert!(!p.guide("ta", &Methods::default(), &[], true).contains("Só no Pix"));
    }

    #[test]
    fn a_question_is_answered_on_the_plans_screen() {
        let mut p = plan(Skill::Rasante);
        assert!(p.guide("lead", &Methods::default(), &[], true).contains("just answer it"));
        assert!(p.guide("lead", &Methods::default(), &[], false).contains("raya plan answer <<"));
        assert!(p.turn_ended("lead", " É uma loja. ") && !p.turn_ended("other", "x") && !p.turn_ended("lead", " "));
        let said = p.user_says("e o checkout?");
        assert!(said.contains("e o checkout?") && said.contains("raya plan agree"));
        // Without a hook, the agent sends it; its closing words are not shown again.
        p.receive("lead", "answer", "Fica em `src`.").unwrap();
        assert!(!p.turn_ended("lead", "Respondi na tela."));
        assert_eq!(p.talk.iter().map(|s| (s.user, s.text.as_str())).collect::<Vec<_>>(), [(false, "É uma loja."), (true, "e o checkout?"), (false, "Fica em `src`.")]);
        // The same agent goes on to a change: what it shows is not repeated as an answer.
        p.receive("lead", "agree", r#"{"title":"Checkout","change":"x","proofs":["y"]}"#).unwrap();
        assert!(!p.turn_ended("lead", "Mostrei o combinado."));
        p.start_rasante(vec!["y".into()], &answers(&[])).unwrap();
        assert!(p.turn_ended("lead", "Pronto."));
        assert_eq!((p.before, p.talk.len()), (3, 4));
        for n in 0..MAX_TALK {
            p.turn_ended("lead", &n.to_string());
        }
        assert_eq!((p.before, p.talk.len()), (0, MAX_TALK));
    }

    #[test]
    fn a_task_of_the_plan_keeps_its_agents_report() {
        let mut p = plan(Skill::Mergulho);
        p.receive("lead", "tasks", TASKS).unwrap();
        p.set_tasks(p.tasks.clone()).unwrap();
        p.tasks[0].task_id = Some("ta".into());
        assert!(p.turn_ended("ta", "Feito.") && p.talk.is_empty());
        assert_eq!(p.carry_over(p.tasks.clone())[0].report, "Feito.");
        assert_eq!(p.tasks[0].report, "Feito.");
        // A new list the user has not answered yet does not lose what is said meanwhile.
        p.proposal = Some(p.tasks.clone());
        p.turn_ended("ta", "Refeito.");
        assert_eq!(p.proposal.unwrap()[0].report, "Refeito.");
    }

    #[test]
    fn a_terminal_that_had_a_name_keeps_it() {
        let agree = r#"{"title":"Outro nome","change":"x","proofs":["y"]}"#;
        let mut p = plan(Skill::Rasante);
        p.named = true;
        p.receive("lead", "agree", agree).unwrap();
        assert_eq!((p.title.as_str(), p.phase), ("Cupom", Phase::Ready));
        p.named = false;
        p.receive("lead", "agree", agree).unwrap();
        assert_eq!(p.title, "Outro nome");
    }

    #[test]
    fn an_agent_is_unheard_until_it_runs_a_plan_command() {
        let mut p = plan(Skill::Mergulho);
        assert!(p.unheard("lead") && !p.unheard("another task"));
        p.heard.push("lead".into());
        assert!(!p.unheard("lead"));
    }
    const TASKS: &str = r#"{"tasks":[{"key":"a","title":"Aplicar"},{"key":"b","title":"Recusar","after":["a"],"proofs":["vencido: avisa"]}]}"#;

    #[test]
    fn an_interview_goes_from_questions_to_tasks_to_running() {
        let mut p = plan(Skill::Mergulho);
        p.receive("lead", "ask", r#"{"title":"Cupons no checkout","known":["já guarda desconto"],"questions":[{"text":"Um ou vários?","options":["Um",{"text":"Vários","note":"ordem"}],"recommended":0},{"text":"E o frete?"}]}"#).unwrap();
        assert_eq!((p.title.as_str(), p.pending().count()), ("Cupons no checkout", 2));
        assert!(p.waits_user("lead") && !p.waits_user("other"));
        // Half the answers are not enough, and nothing is noted.
        assert_eq!(p.answer(&answers(&[("q1", "Um")])), None);
        assert_eq!(p.pending().count(), 2);
        let said = p.answer(&answers(&[("q1", "Um"), ("q2", "só nos produtos, como no app antigo")])).unwrap();
        assert!(said.contains("E o frete?") && said.contains("só nos produtos, como no app antigo"));
        assert!(!p.waits_user("lead"));
        p.receive("lead", "tasks", TASKS).unwrap();
        assert_eq!(p.phase, Phase::Ready);
        let list = p.tasks.clone();
        p.set_tasks(list).unwrap();
        assert_eq!(p.phase, Phase::Running);
        // The second agent hears what was decided and what to prove.
        let prompt = p.task_prompt(&p.tasks[1]);
        assert!(prompt.starts_with("Recusar") && prompt.contains("vencido: avisa") && prompt.contains("Um ou vários? → Um"), "{prompt}");
    }

    #[test]
    fn a_new_round_replaces_the_one_not_answered() {
        let mut p = plan(Skill::Mergulho);
        p.receive("lead", "ask", r#"{"questions":[{"text":"velha?"}]}"#).unwrap();
        p.receive("lead", "ask", r#"{"questions":[{"text":"nova?"}]}"#).unwrap();
        assert_eq!(p.pending().map(|q| q.text.as_str()).collect::<Vec<_>>(), ["nova?"]);
    }

    #[test]
    fn a_running_plan_changes_only_when_the_user_agrees() {
        let mut p = plan(Skill::Mergulho);
        p.receive("lead", "tasks", TASKS).unwrap();
        let list = p.tasks.clone();
        p.set_tasks(list).unwrap();
        p.tasks[0].task_id = Some("ta".into());
        p.tasks[0].landed = true;
        p.tasks[1].task_id = Some("tb".into());
        p.receive("tb", "found", r#"{"found":"o gateway trava o valor","question":"cobrar só no fim?","options":["Sim"],"recommended":7}"#).unwrap();
        assert!(p.waits_user("tb") && !p.waits_user("lead"));
        assert_eq!(p.finding.as_ref().unwrap().question.recommended, None);
        let (worker, lead) = p.answer_finding("Sim, no fim").unwrap();
        assert!(worker.contains("Sim, no fim") && lead.contains("o gateway trava o valor") && lead.contains("Recusar"));
        assert!(!p.waits_user("tb"));
        // The lead forgot the task already merged: it stays. Today's list is untouched.
        p.receive("lead", "tasks", r#"{"tasks":[{"key":"b","title":"Recusar","after":["c"]},{"key":"c","title":"Cobrar no fim"}]}"#).unwrap();
        let next = p.proposal.clone().unwrap();
        assert_eq!(next.iter().map(|t| t.key.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]);
        assert_eq!(next[1].task_id.as_deref(), Some("tb"));
        assert_eq!(p.tasks.len(), 2);
        assert!(p.waits_user("lead"));
        p.receive("lead", "keep", "").unwrap();
        assert!(p.proposal.is_none() && !p.waits_user("lead"));
    }

    #[test]
    fn rasante_waits_for_the_go_ahead() {
        let mut p = plan(Skill::Rasante);
        assert!(p.receive("lead", "agree", r#"{"change":"guarda o filtro"}"#).is_err());
        p.receive("lead", "agree", r#"{"change":"guarda o filtro","proofs":["volto: abre em Pagos"],"questions":[{"text":"por aparelho?"}]}"#).unwrap();
        assert_eq!(p.phase, Phase::Ready);
        assert_eq!(p.start_rasante(vec!["x".into()], &HashMap::new()), None);
        let go = p.start_rasante(vec!["volto: abre em Pagos".into(), " ".into(), "minha prova".into()], &answers(&[("q1", "sim")])).unwrap();
        assert!(go.contains("minha prova") && go.contains("sim"));
        assert_eq!((p.phase, p.proofs.len()), (Phase::Running, 2));
    }

    #[test]
    fn tasks_that_cannot_run_are_refused() {
        let t = |key: &str, after: &[&str]| PlanTask { key: key.into(), title: key.into(), after: after.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        assert!(check_tasks(vec![]).is_err());
        assert!(check_tasks(vec![t("a", &["b"]), t("b", &["a"])]).unwrap_err().contains("circle"));
        assert!(check_tasks(vec![t("a", &["z"])]).unwrap_err().contains("not in the list"));
        assert!(check_tasks(vec![t("a", &[]), t("a", &[])]).is_err());
        assert_eq!(check_tasks(vec![t("b", &["a"]), t("a", &[])]).unwrap().len(), 2);
    }

    #[test]
    fn only_the_lead_leads() {
        let mut p = plan(Skill::Mergulho);
        assert!(p.receive("someone", "ask", r#"{"questions":["x"]}"#).is_err());
        assert!(p.receive("lead", "ask", "not json").unwrap_err().contains("guide"));
        assert!(p.receive("lead", "agree", "{}").is_err());
    }

    #[test]
    fn the_guide_fits_who_asks() {
        let mut p = plan(Skill::Mergulho);
        let kept = [Kept { project_id: "shop".into(), text: "E no parcelado?".into() }, Kept { project_id: "other".into(), text: "não é daqui".into() }];
        let lead = p.guide("lead", &Methods::default(), &kept, true);
        assert!(lead.contains("# Mergulho") && lead.contains("raya plan ask <<") && lead.contains("E no parcelado?") && !lead.contains("não é daqui"));
        p.receive("lead", "tasks", TASKS).unwrap();
        p.tasks[1].task_id = Some("tb".into());
        let worker = p.guide("tb", &Methods::default(), &kept, true);
        assert!(worker.contains("# Rasante") && worker.contains("raya plan found") && !worker.contains("raya plan tasks <<") && worker.contains("vencido: avisa"));
        // The agent answers in the request's language, not the window's.
        assert!(worker.contains("in the language of their own request") && worker.contains("The user asked:\nquero cupom"));
        // A skill the user rewrote is the one the agent gets; Raya's own text is not kept twice.
        let mut mine = Methods::default();
        mine.set(Skill::Mergulho, "# Meu jeito");
        assert!(p.guide("lead", &mine, &[], true).starts_with("# Meu jeito"));
        mine.set(Skill::Mergulho, original(Skill::Mergulho, true));
        assert_eq!(mine, Methods::default());
    }

    #[test]
    fn what_was_saved_comes_back_the_same() {
        let mut p = plan(Skill::Mergulho);
        p.receive("lead", "ask", r#"{"known":["a"],"questions":[{"text":"q?","options":["x"]}]}"#).unwrap();
        p.turn_ended("lead", "ok");
        p.turn_ended("lead", "Uma resposta.");
        let back: Plan = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back, p);
    }
}
