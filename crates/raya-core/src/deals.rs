//! What was agreed in the plans, kept true after the merge. Each sentence of a plan's "how it is
//! proved" becomes a deal, tied to a test of the project that Raya itself saw fail without the
//! behaviour and pass with it. When the base branch moves, Raya runs those tests again in a copy
//! of its own and says which commit (and which task) broke which sentence.
//!
//! No model runs here, and nothing runs on a timer: only when an agent asks for a test to be
//! seen, and when the base branch moved.

use crate::exec::{self, Ran};
use crate::model::{AppState, Location, PrState, Project, Task};
use crate::plan::{Phase, Plan, Skill};
use crate::{git, tasks};
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::time::Duration;

/// One agreed sentence.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Deal {
    pub id: String,
    pub project_id: String,
    pub plan_id: String,
    /// The plan's title: the plan may be deleted, the deal stays.
    pub plan: String,
    pub text: String,
    /// The task that delivers it.
    pub task_id: String,
    /// The base branch's commit when that work was agreed.
    pub since: String,
    /// The base commit in which this work was last looked for.
    pub looked: String,
    /// Its work reached the base branch.
    pub landed: bool,
    pub proof: Option<Proof>,
    pub look: Option<Look>,
    /// The user said it does not count any more.
    pub retired: bool,
    /// What the last run on the base branch said, and on which commit.
    pub check: Check,
    pub checked: String,
    /// The last base commit where it held.
    pub held: String,
    /// What the last run that did not hold printed.
    pub said: String,
    pub broke: Option<Broke>,
    /// The task whose agent was asked to put it right.
    pub sent: Option<String>,
}

/// The test that stands for a deal.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Proof {
    /// The project's test command, as the user allowed it.
    pub run: String,
    /// What picks this one test.
    pub args: Vec<String>,
    /// The test's name, as the runner prints it.
    pub name: String,
    /// The file it is in, from the project's top.
    pub file: String,
    /// The folder the command runs in, from the project's top. Empty: the top.
    #[serde(rename = "in")]
    pub dir: String,
    /// The test itself, and its mark (see `mark`).
    pub test: String,
    pub mark: String,
    /// An earlier version of the test the base branch may still have.
    pub before: String,
    pub red: bool,
    pub green: bool,
    pub red_said: String,
    pub green_said: String,
}

/// Something only the user can judge: the agent shows it, the user decides.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Look {
    pub file: String,
    pub ok: Option<bool>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Broke {
    pub commit: String,
    /// The commit's first line.
    pub subject: String,
    pub task_id: Option<String>,
    pub task: String,
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Check {
    #[default]
    None,
    Holds,
    Broken,
    /// It could not be told: the tests do not build there, or it never passed there.
    Unsure,
    /// The test itself is another one now.
    Changed,
}

/// A command the user allowed Raya to run in a project.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct Allowed {
    pub project_id: String,
    pub run: String,
    /// False: an agent asked, the user has not answered.
    pub yes: bool,
}

/// What the window shows for a deal.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum State {
    /// Being built.
    Open,
    Holds,
    Broken,
    /// Its agent was asked to put it right, or to prove it.
    Sent,
    Unproven,
    Changed,
    Unsure,
    /// Waits for the user's eyes.
    Look,
    Seen,
    Retired,
}

impl Deal {
    pub fn proven(&self) -> bool {
        self.proof.as_ref().is_some_and(|p| p.red && p.green)
    }

    pub fn state(&self) -> State {
        if self.retired {
            return State::Retired;
        }
        let trouble = match (&self.look, self.check) {
            (Some(l), _) if self.proof.is_none() => match l.ok {
                None => return State::Look,
                Some(true) => return State::Seen,
                Some(false) => State::Broken,
            },
            (_, Check::Broken) => State::Broken,
            (_, Check::Changed) => State::Changed,
            (_, Check::Unsure) => return State::Unsure,
            (_, Check::Holds) => return State::Holds,
            _ if self.proven() => return State::Holds,
            _ if !self.landed => return State::Open,
            _ => State::Unproven,
        };
        if self.sent.is_some() { State::Sent } else { trouble }
    }

    /// Whether its test runs again when the base branch moves.
    pub fn kept(&self) -> bool {
        self.landed && !self.retired && self.proven()
    }

    /// Whether the base branch at `tip` still has to be asked about this deal.
    pub fn to_check(&self, tip: &str) -> bool {
        self.kept() && self.checked != tip
    }

    /// Raya ran the test in the agent's folder. `test`: the test as it is there now. Answers
    /// what the agent has to know.
    pub fn record(&mut self, asked: &Proof, test: String, saw: Saw) -> String {
        let now = mark(&test);
        let old = self.proof.take().unwrap_or_default();
        let same = old.mark == now;
        let before = if same || old.mark.is_empty() || !old.green { old.before.clone() } else { old.mark.clone() };
        let mut p = Proof { test: clip(&test, 4000), mark: now, before, red: false, green: false, red_said: String::new(), green_said: String::new(), ..asked.clone() };
        if same {
            (p.red, p.green, p.red_said, p.green_said) = (old.red, old.green, old.red_said.clone(), old.green_said.clone());
        }
        let said = match saw {
            Saw::NotRun(why) => {
                // Nothing was seen: what was known stays.
                self.proof = (!old.name.is_empty()).then_some(old);
                return format!("NOT RUN. {why}");
            }
            Saw::Fail(out) => {
                (p.red, p.green, p.red_said) = (true, false, out);
                "RED: Raya saw this test fail. Now make the behaviour work, without touching the test, and run the same command again."
            }
            Saw::Pass(out) if p.red => {
                (p.green, p.green_said) = (true, out);
                self.look = None;
                if matches!(self.check, Check::Changed) {
                    self.check = Check::None;
                    self.checked.clear();
                }
                if !matches!(self.check, Check::Broken) {
                    self.sent = None;
                }
                "PROVEN: seen failing without the behaviour and passing with it. Raya runs it again whenever the base branch moves."
            }
            Saw::Pass(_) if old.red && !same => "PASSES, but the test is not the one Raya saw failing: it was edited since. Break the behaviour on purpose (in the code, not in the test), run this command, undo the break and run it once more.",
            Saw::Pass(_) => "PASSES, but Raya has not seen it fail, so it may prove nothing. Break the behaviour on purpose (one small change in the code, not in the test), run this command, undo the break and run it once more.",
        };
        self.proof = Some(p);
        said.into()
    }

    /// What the run on the base branch at `tip` means for this deal. `test`: the test as it is
    /// there, None when it is gone.
    pub fn judge(&mut self, tip: &str, test: Option<&str>, saw: Saw) {
        let Some(p) = &self.proof else { return };
        let now = test.map(mark).unwrap_or_default();
        let same = now == p.mark || (!p.before.is_empty() && now == p.before);
        self.checked = tip.into();
        let (check, said) = match saw {
            _ if !same => (Check::Changed, String::new()),
            Saw::Pass(_) => (Check::Holds, String::new()),
            Saw::NotRun(why) => (Check::Unsure, why),
            // It has to have held there once: otherwise the folder may be what differs.
            Saw::Fail(out) if self.held.is_empty() => (Check::Unsure, out),
            Saw::Fail(out) => (Check::Broken, out),
        };
        if check == Check::Holds {
            self.held = tip.into();
            self.sent = None;
        }
        if check != Check::Broken {
            self.broke = None;
        }
        (self.check, self.said) = (check, said);
    }
}

// ---------- Reading a run ----------

/// What a run of one test showed, with the part of the output worth keeping.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Saw {
    Pass(String),
    Fail(String),
    /// The test did not run: it does not build, was not found, took too long.
    NotRun(String),
}

/// A failure to build or to find the test is not a failing test.
const NEVER_RAN: &[&str] = &[
    "could not compile",
    "no test target",
    "command not found",
    "is not recognized as",
    "missing script",
    "cannot find module",
    "cannot find package",
    "failed to resolve import",
    "syntaxerror",
    "transform failed",
    "modulenotfounderror",
    "importerror",
    "[build failed]",
    "[setup failed]",
    "compilation error",
    "compilation failure",
    "no test files found",
    "no test suite found",
    "no tests found",
    "no tests ran",
    "no tests to run",
];
const FAILED: &[&str] = &["FAILED", "FAIL", "✗", "✘", "✖", "✕", "×", "not ok", "●"];

pub fn saw(ran: &Ran, name: &str) -> Saw {
    let text = plain(&ran.text);
    let low = text.to_lowercase();
    if ran.timed_out {
        return Saw::NotRun("It took too long and was stopped. Pick only this test.".into());
    }
    let sign = NEVER_RAN.iter().find(|s| low.contains(**s));
    if ran.ok {
        let counts = passed(&low);
        let none = if counts.is_empty() { low.contains("skipped") || sign.is_some_and(|s| s.starts_with("no test")) } else { counts.iter().all(|n| *n == 0) };
        return if none { Saw::NotRun(format!("The command ended well, but no test ran: \"{name}\" was not found.")) } else { Saw::Pass(tail(&text, 6)) };
    }
    let short = short_name(name);
    // "test cart::clears ... FAILED": the runner itself says so.
    let is_file = Path::new(short).extension().is_some_and(|e| e.len() <= 4) && !short.contains(' ');
    let told = !is_file && text.lines().any(|l| l.contains(short) && FAILED.iter().any(|f| l.contains(f)));
    if told || (sign.is_none() && text.contains(short)) {
        return Saw::Fail(why(&text, short));
    }
    let end = tail(&text, 20);
    match sign {
        Some(_) => Saw::NotRun(format!("The test did not get to run, and that does not count as failing. End of the output:\n{end}")),
        None => Saw::NotRun(format!("The command failed, but \"{name}\" does not show in its output: \"name\" has to be the test's name as the runner prints it. End of the output:\n{end}")),
    }
}

/// How many tests each summary says passed: "3 passed", "3 passing", "pass 3".
fn passed(low: &str) -> Vec<u32> {
    let words: Vec<&str> = low.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let mut out = Vec::new();
    for w in words.windows(2) {
        if matches!(w[1], "passed" | "passing") {
            out.extend(w[0].parse::<u32>().ok());
        } else if w[0] == "pass" {
            out.extend(w[1].parse::<u32>().ok());
        }
    }
    out
}

/// The output without terminal colours.
fn plain(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            if c != '\r' {
                out.push(c);
            }
        } else if chars.next_if_eq(&'[').is_some() {
            while chars.next().is_some_and(|c| !c.is_ascii_alphabetic()) {}
        }
    }
    out
}

fn tail(text: &str, lines: usize) -> String {
    let all: Vec<&str> = text.lines().map(str::trim_end).filter(|l| !l.trim().is_empty()).collect();
    clip(&all[all.len().saturating_sub(lines)..].join("\n"), 2000)
}

/// The lines that say why it failed, not the whole report.
fn why(text: &str, name: &str) -> String {
    const SIGNS: &[&str] = &["panicked at", "AssertionError", "assertion", "Expected", "expected", "Error:", "assert"];
    let trace = |l: &str| ["node:internal", "node:async_hooks", "node_modules", "stack:", "RUST_BACKTRACE"].iter().any(|s| l.contains(s));
    let all: Vec<&str> = text.lines().map(str::trim_end).filter(|l| !l.trim().is_empty() && !trace(l)).collect();
    let from = all.iter().position(|l| l.contains(name)).unwrap_or(0);
    let at = all.iter().skip(from).position(|l| SIGNS.iter().any(|s| l.contains(s))).map(|i| i + from);
    match at {
        Some(i) => {
            let some = &all[i..(i + 6).min(all.len())];
            let edge = some.iter().map(|l| l.len() - l.trim_start().len()).min().unwrap_or(0);
            clip(&some.iter().map(|l| l.get(edge..).unwrap_or(l)).collect::<Vec<_>>().join("\n"), 800)
        }
        None => clip(&tail(text, 8), 800),
    }
}

fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.into();
    }
    format!("{}…", text.chars().take(max).collect::<String>().trim_end())
}

// ---------- The test itself ----------

/// The last part of a test's name: `cart::tests::clears` and `cart > clears` are both "clears".
fn short_name(name: &str) -> &str {
    let name = name.rsplit("::").next().unwrap_or(name);
    let name = name.rsplit(" > ").next().unwrap_or(name);
    name.split_once('[').map_or(name, |(n, _)| if n.is_empty() { name } else { n }).trim()
}

/// The text of one test inside its file: from the line that names it to the line that closes it,
/// told by the indentation (Rust, JavaScript, Python, Go…). The whole file when the name is
/// written nowhere in it.
pub fn test_text(source: &str, name: &str) -> String {
    let short = short_name(name);
    let lines: Vec<&str> = source.lines().collect();
    let names = |l: &&str| {
        l.match_indices(short).any(|(i, _)| {
            let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            !word(l[..i].chars().next_back()) && !word(l[i + short.len()..].chars().next())
        })
    };
    let opens = |l: &str| ["fn ", "def ", "func ", "function ", "test(", "it(", "test.", "it.", "void ", "@Test"].iter().any(|k| l.contains(k));
    let found: Vec<usize> = (0..lines.len()).filter(|i| names(&lines[*i])).collect();
    let Some(at) = found.iter().copied().find(|i| opens(lines[*i])).or(found.first().copied()) else {
        return source.trim().to_string();
    };
    let deep = |l: &str| l.len() - l.trim_start().len();
    let own = deep(lines[at]);
    let mut end = at + 1;
    while end < lines.len() && (lines[end].trim().is_empty() || deep(lines[end]) > own) {
        end += 1;
    }
    if end < lines.len() && lines[end].trim_start().starts_with(['}', ')', ']']) {
        end += 1;
    }
    lines[at..end].join("\n").trim_end().to_string()
}

/// A short mark of a test's text: the same when only the spacing changed.
pub fn mark(test: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for line in test.lines().map(str::trim).filter(|l| !l.is_empty()) {
        for b in line.bytes().chain([b'\n']) {
            h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
        }
    }
    format!("{h:016x}")
}

// ---------- From the plans ----------

/// The same sentence, whatever its punctuation and capitals.
fn same(a: &str, b: &str) -> bool {
    let key = |s: &str| s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect::<String>();
    key(a) == key(b)
}

/// Every sentence agreed in a plan under way, with the task that delivers it.
fn agreed(p: &Plan) -> Vec<(String, String)> {
    match p.skill {
        _ if p.phase != Phase::Running => vec![],
        Skill::Rasante => p.proofs.iter().map(|x| (p.lead.clone(), x.clone())).collect(),
        Skill::Mergulho => p.tasks.iter().filter_map(|t| t.task_id.clone().map(|id| (id, t))).flat_map(|(id, t)| t.proofs.iter().map(move |x| (id.clone(), x.clone()))).collect(),
    }
}

/// Brings the deals up to date with a plan that started or changed. What already reached the
/// base branch stays, whatever the plan says now.
pub fn follow_plan(st: &mut AppState, plan_id: &str, tip: &str) {
    let Some(p) = st.plans.iter().find(|p| p.id == plan_id) else { return };
    let now = agreed(p);
    st.deals.retain(|d| d.plan_id != p.id || d.landed || now.iter().any(|(id, x)| *id == d.task_id && same(x, &d.text)));
    for d in st.deals.iter_mut().filter(|d| d.plan_id == p.id) {
        d.plan = p.title.clone();
    }
    for (task_id, text) in now {
        let landed = p.task_of(&task_id).is_some_and(|t| t.landed);
        if landed || st.deals.iter().any(|d| d.plan_id == p.id && d.task_id == task_id && same(&d.text, &text)) {
            continue;
        }
        st.deals.push(Deal { id: tasks::new_id(), project_id: p.project_id.clone(), plan_id: p.id.clone(), plan: p.title.clone(), text, task_id, since: tip.into(), ..Default::default() });
    }
}

/// Lets go of what a deleted task will not deliver any more.
pub fn forget_task(st: &mut AppState) {
    let there: HashSet<&str> = st.tasks.iter().map(|t| t.id.as_str()).collect();
    st.deals.retain(|d| d.landed || there.contains(d.task_id.as_str()));
    for d in &mut st.deals {
        if d.sent.as_ref().is_some_and(|id| !there.contains(id.as_str())) {
            d.sent = None;
        }
    }
}

// ---------- `raya plan prove` ----------

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct Shown {
    /// The agreed sentence.
    pub proof: String,
    #[serde(flatten)]
    pub test: Proof,
    /// A picture, for what only the user can judge.
    pub look: String,
}

pub fn read_shown(json: &str) -> Result<Vec<Shown>, String> {
    #[derive(Deserialize)]
    struct In {
        proofs: Vec<Shown>,
    }
    let mut list = crate::plan::read::<In>(json)?.proofs;
    if list.is_empty() {
        return Err("No proof came in.".into());
    }
    for s in &mut list {
        s.test.run = one_line(&s.test.run);
        s.test.name = s.test.name.trim().to_string();
        s.test.dir = s.test.dir.trim().trim_matches('/').trim_start_matches("./").to_string();
        s.test.file = s.test.file.trim().trim_start_matches("./").replace('\\', "/");
        if s.test.dir == "." {
            s.test.dir.clear();
        }
        if s.proof.trim().is_empty() {
            return Err("Every item needs \"proof\": the agreed sentence, word for word.".into());
        }
        if !s.look.trim().is_empty() {
            continue;
        }
        if s.test.run.is_empty() || s.test.name.is_empty() || s.test.file.is_empty() {
            return Err(format!("\"{}\" needs \"run\", \"name\" and \"file\" (or \"look\", for what only eyes can judge).", s.proof));
        }
        for p in [&s.test.file, &s.test.dir] {
            if p.starts_with('/') || p.contains(':') || p.split('/').any(|x| x == "..") {
                return Err(format!("\"{p}\" has to be a path inside the project, from its top folder."));
            }
        }
    }
    Ok(list)
}

pub fn one_line(run: &str) -> String {
    run.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The deal a sentence is about, among the ones `task_id` answers for (its own, and the ones it
/// was asked to put right).
pub fn find<'a>(deals: &'a mut [Deal], task_id: &str, text: &str) -> Option<&'a mut Deal> {
    deals.iter_mut().find(|d| !d.retired && (d.task_id == task_id || d.sent.as_deref() == Some(task_id)) && same(&d.text, text))
}

pub fn answers_for(st: &AppState, task_id: &str) -> bool {
    st.deals.iter().any(|d| d.task_id == task_id || d.sent.as_deref() == Some(task_id))
}

/// Whether the user allowed this command in this project. A new one is noted, for the window to ask.
pub fn allowed(st: &mut AppState, project_id: &str, run: &str) -> bool {
    match st.allowed.iter().find(|a| a.project_id == project_id && a.run == run) {
        Some(a) => a.yes,
        None => {
            st.allowed.push(Allowed { project_id: project_id.into(), run: run.into(), yes: false });
            false
        }
    }
}

/// The user's yes, once per command and project.
pub fn allow(st: &mut AppState, project_id: &str, run: &str) {
    allowed(st, project_id, run);
    for a in st.allowed.iter_mut().filter(|a| a.project_id == project_id && a.run == run) {
        a.yes = true;
    }
}

/// Runs one test in `folder` (a checkout of the project) and says what it showed.
pub fn run_test(folder: &Location, p: &Proof, limit: Duration) -> Saw {
    let dir = if p.dir.is_empty() { folder.clone() } else { folder.with_path(tasks::join(folder, folder.path(), &native(folder, &p.dir))) };
    match exec::run_shell(&dir, &p.run, &p.args, limit) {
        Ok(ran) => saw(&ran, &p.name),
        Err(e) => Saw::NotRun(e.to_string()),
    }
}

/// The test as it is written in `folder` now. None: the file is not there.
pub fn test_in(folder: &Location, p: &Proof) -> Option<String> {
    let path = tasks::join(folder, folder.path(), &native(folder, &p.file));
    let source = std::fs::read(tasks::host_view(folder, &path)).ok()?;
    Some(test_text(&String::from_utf8_lossy(&source), &p.name))
}

fn native(loc: &Location, rel: &str) -> String {
    if loc.is_unix() { rel.to_string() } else { rel.replace('/', "\\") }
}

// ---------- After the merge ----------

/// Which of these deals' work is in the base branch at `tip` now (by id). Each is looked for
/// once per commit.
pub fn arrived(repo: &Location, base: &str, tip: &str, deals: &[Deal], list: &[Task]) -> HashSet<String> {
    let mut out: HashSet<String> = HashSet::new();
    for d in deals.iter().filter(|d| !d.landed && d.looked != tip && d.since != tip) {
        let task = list.iter().find(|t| t.id == d.task_id && t.draft.is_none());
        let merged = task.filter(|t| !t.in_project && !t.branch.is_empty()).is_some_and(|t| {
            (git::is_ancestor(repo, &t.branch, base) == Some(true) && git::is_ancestor(repo, &t.branch, &d.since) == Some(false)) || t.pr.as_ref().is_some_and(|p| p.state == PrState::Merged)
        });
        // Work done right on the base, or brought in some other way: its test is there.
        let there = || d.proof.as_ref().filter(|p| p.green).is_some_and(|p| shown_at(repo, tip, &p.file).is_some_and(|s| mark(&test_text(&s, &p.name)) == p.mark));
        if merged || there() {
            out.insert(d.id.clone());
            // Right on the base there is no merge to tell: what was agreed together came together.
            if task.is_some_and(|t| t.in_project) {
                out.extend(deals.iter().filter(|o| o.task_id == d.task_id).map(|o| o.id.clone()));
            }
        }
    }
    out
}

fn shown_at(repo: &Location, commit: &str, file: &str) -> Option<String> {
    exec::run(repo, "git", &["show", &format!("{commit}:{file}")]).ok()
}

/// Runs the tests of these deals on the base branch at `tip`, in Raya's own copy of the project,
/// and leaves in each what it found. A test that fails is run once more before anything is said;
/// if it broke, the commits since it last held are searched for the one that did it.
pub fn check(project: &Project, tip: &str, deals: &mut [Deal], list: &[Task], install: bool) -> Result<()> {
    let repo = &project.location;
    let copy = Copy { repo, folder: own_copy(project)?, install };
    copy.at(tip, deals)?;
    for d in deals.iter_mut() {
        let Some(p) = d.proof.clone() else { continue };
        let test = test_in(&copy.folder, &p);
        let saw = if test.is_some() { copy.run(&p) } else { Saw::NotRun(String::new()) };
        d.judge(tip, test.as_deref(), saw);
    }
    // It arrived together with something else and fails: if it held at the commit that brought
    // it, what came after is what broke it.
    for i in 0..deals.len() {
        let d = &deals[i];
        let Some(p) = d.proof.clone().filter(|_| d.check == Check::Unsure && d.held.is_empty() && !d.since.is_empty()) else { continue };
        let line = first_parents(repo, &d.since, tip);
        let Some(landing) = line.iter().find(|c| shown_at(repo, c, &p.file).is_some_and(|s| mark(&test_text(&s, &p.name)) == p.mark)).filter(|c| *c != tip) else { continue };
        copy.at(landing, deals)?;
        if copy.fails(&p) == Some(false) {
            copy.at(tip, deals)?;
            if let saw @ Saw::Fail(_) = copy.run(&p) {
                let test = test_in(&copy.folder, &p);
                deals[i].held = landing.clone();
                deals[i].judge(tip, test.as_deref(), saw);
            }
        }
    }
    // One search per starting point: deals that held up to the same commit share it.
    let mut lost: HashMap<String, Vec<usize>> = HashMap::new();
    for (i, d) in deals.iter().enumerate().filter(|(_, d)| d.check == Check::Broken && d.broke.is_none()) {
        lost.entry(d.held.clone()).or_default().push(i);
    }
    let mut blame = HashMap::new();
    for (held, who) in lost {
        let line = first_parents(repo, &held, tip);
        let line: Vec<&str> = line.iter().map(String::as_str).collect();
        search(&line, &who, &mut |commit, who| copy.at(commit, deals).map(|()| who.iter().map(|i| copy.fails(deals[*i].proof.as_ref().unwrap())).collect()).unwrap_or_default(), &mut blame);
    }
    for (i, commit) in blame {
        let subject = exec::run(repo, "git", &["log", "-1", "--format=%s", &commit]).unwrap_or_default();
        let task = culprit(repo, &commit, &subject, tip, list);
        deals[i].broke = Some(Broke { task_id: task.map(|t| t.id.clone()), task: task.map(|t| t.title.clone()).unwrap_or_default(), commit, subject });
    }
    Ok(())
}

/// The commits of the base branch after `from`, up to `tip`, oldest first.
fn first_parents(repo: &Location, from: &str, tip: &str) -> Vec<String> {
    let out = exec::run(repo, "git", &["rev-list", "--first-parent", "--reverse", &format!("{from}..{tip}")]).unwrap_or_default();
    out.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect()
}

/// Finds, for each of `who`, the first commit of `line` (oldest first) where its test fails. All
/// of them fail at the last one. `fails` says which of the asked fail at a commit; an empty
/// answer, or None for one of them, is "cannot tell", and that one is left without a name.
fn search<'a>(line: &[&'a str], who: &[usize], fails: &mut impl FnMut(&'a str, &[usize]) -> Vec<Option<bool>>, out: &mut HashMap<usize, String>) {
    let Some(last) = line.last() else { return };
    if who.is_empty() {
        return;
    }
    if line.len() == 1 {
        out.extend(who.iter().map(|i| (*i, last.to_string())));
        return;
    }
    let mid = (line.len() - 1) / 2;
    let told = fails(line[mid], who);
    let pick = |want: bool| who.iter().zip(&told).filter(|(_, t)| **t == Some(want)).map(|(i, _)| *i).collect::<Vec<_>>();
    let (red, green) = (pick(true), pick(false));
    search(&line[..=mid], &red, fails, out);
    search(&line[mid + 1..], &green, fails, out);
}

/// The task that brought `commit` into the base branch.
fn culprit<'a>(repo: &Location, commit: &str, subject: &str, tip: &str, list: &'a [Task]) -> Option<&'a Task> {
    // "Merge pull request #65 from…", "Coupon field (#65)".
    let numbers: Vec<u32> = subject.split('#').skip(1).filter_map(|s| s.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).collect();
    if let Some(t) = list.iter().find(|t| t.pr.as_ref().is_some_and(|p| numbers.contains(&p.number))) {
        return Some(t);
    }
    let own = || list.iter().filter(|t| t.draft.is_none() && !t.in_project && !t.branch.is_empty());
    let parent = format!("{commit}^1");
    let inside = |a: &str, b: &str| git::is_ancestor(repo, a, b) == Some(true);
    // A merge commit: it has the task's branch, and the commit before it does not.
    if let Some(t) = own().find(|t| inside(&t.branch, commit) && !inside(&t.branch, &parent)) {
        return Some(t);
    }
    // A branch that was simply added on top: the merged branch that ends closest after it.
    own()
        .filter(|t| inside(commit, &t.branch) && inside(&t.branch, tip))
        .min_by_key(|t| exec::run(repo, "git", &["rev-list", "--count", &format!("{commit}..{}", t.branch)]).ok().and_then(|n| n.trim().parse::<u32>().ok()).unwrap_or(u32::MAX))
}

/// Raya's own checkout of a project, where the base branch is tested: the user's folder, with
/// whatever is open in it, is never touched. Made the first time it is needed.
struct Copy<'a> {
    repo: &'a Location,
    folder: Location,
    install: bool,
}

/// Where that checkout is: `~/.raya/check/<project>/<folder name>`.
fn own_copy(project: &Project) -> Result<Location> {
    let loc = &project.location;
    let (inside, _) = tasks::raya_dir(loc)?;
    let name = match tasks::folder_name(loc.path()) {
        n if n.is_empty() || n.contains(':') => "project",
        n => n,
    };
    let path = [&project.id, name].iter().fold(tasks::join(loc, &inside, "check"), |at, part| tasks::join(loc, &at, part));
    Ok(loc.with_path(path))
}

/// The project left Raya: its copy goes too.
pub fn drop_copy(project: &Project) {
    let Ok(folder) = own_copy(project) else { return };
    let host = tasks::host_view(&folder, folder.path());
    if Path::new(&host).exists() {
        let _ = git::worktree_remove(&project.location, folder.path());
        if let Some(parent) = Path::new(&host).parent() {
            let _ = std::fs::remove_dir_all(parent);
        }
    }
}

const TEST_LIMIT: Duration = Duration::from_secs(15 * 60);

impl Copy<'_> {
    /// Puts the copy at `commit`, with its dependencies.
    fn at(&self, commit: &str, deals: &[Deal]) -> Result<()> {
        let host = tasks::host_view(&self.folder, self.folder.path());
        // Without its own `.git`, git would look for a repository further up and act there.
        if Path::new(&host).join(".git").is_file() {
            exec::run(&self.folder, "git", &["checkout", "--force", "--detach", "--quiet", commit])?;
        } else {
            if let Some(parent) = Path::new(&host).parent() {
                let _ = std::fs::remove_dir_all(parent);
                std::fs::create_dir_all(parent)?;
            }
            git::worktree_prune(self.repo);
            exec::run(self.repo, "git", &["worktree", "add", "--force", "--detach", self.folder.path(), commit])?;
            tasks::copy_env_files(self.repo, self.folder.path());
        }
        if !self.install {
            return Ok(());
        }
        let mut dirs: Vec<String> = vec![String::new()];
        dirs.extend(deals.iter().filter_map(|d| d.proof.as_ref()).map(|p| p.dir.clone()));
        dirs.sort();
        dirs.dedup();
        for dir in dirs {
            let at = if dir.is_empty() { self.folder.clone() } else { self.folder.with_path(tasks::join(&self.folder, self.folder.path(), &native(&self.folder, &dir))) };
            let Some(cmd) = tasks::install_command(&at, at.path()) else { continue };
            // Installed once for each list of dependencies.
            let text = |f: &str| std::fs::read_to_string(Path::new(&tasks::host_view(&at, at.path())).join(f)).unwrap_or_default();
            let now = mark(&["package.json", "package-lock.json", "pnpm-lock.yaml", "yarn.lock", "bun.lock"].map(text).join("\n"));
            let note = Path::new(&host).with_file_name(format!("deps-{}", mark(&dir)));
            if std::fs::read_to_string(&note).is_ok_and(|was| was == now) {
                continue;
            }
            let ran = exec::run_shell(&at, cmd, &[], TEST_LIMIT)?;
            if !ran.ok {
                return Err(anyhow!("{cmd}: {}", tail(&plain(&ran.text), 6)));
            }
            std::fs::write(&note, now)?;
        }
        Ok(())
    }

    /// Runs a test, and a failing one once more: a test that fails now and then is not a break.
    fn run(&self, p: &Proof) -> Saw {
        match run_test(&self.folder, p, TEST_LIMIT) {
            Saw::Fail(_) => run_test(&self.folder, p, TEST_LIMIT),
            saw => saw,
        }
    }

    /// None: it cannot be told here (it does not build, or the test is not there yet).
    fn fails(&self, p: &Proof) -> Option<bool> {
        test_in(&self.folder, p)?;
        match self.run(p) {
            Saw::Pass(_) => Some(false),
            Saw::Fail(_) => Some(true),
            Saw::NotRun(_) => None,
        }
    }
}

// ---------- What the agents are told ----------

pub const PROVE_HELP: &str = r#"**The proof of each agreed situation**, which Raya keeps

raya plan prove <<'EOF'
{"proofs": [{
  "proof": "the agreed situation, word for word",
  "run": "npx vitest run",
  "args": ["tests/coupon.test.ts", "-t", "refuses an expired coupon"],
  "name": "refuses an expired coupon",
  "file": "tests/coupon.test.ts",
  "in": ""
}]}
EOF

Raya itself runs "run" followed by "args" and looks at the result, so do this at two moments: with the test written and the behaviour missing (it has to fail), and with the behaviour working (it has to pass). If the behaviour came first, break it on purpose for a moment, in the code and not in the test, and undo it. A test that does not build does not count as failing.
From then on Raya runs that one test whenever the base branch moves, and tells the user which change broke it.
"run" is the project's own test command, the same words in every proof: the user allows each different one. "args" picks this one test. "name" is its name as the runner prints it. "in" is the folder to run in, from the project's top; empty for the top.
For what only eyes can judge (a colour, a layout), send a screenshot instead: {"proof": "...", "look": "/full/path/shot.png"}. The user decides.
Prove every agreed situation before you say the work is ready. The command waits for the tests: give the shell call a long timeout (600000 ms). It does not end your turn. If a situation cannot be proven like this, say so in the final report."#;

fn command(p: &Proof) -> String {
    let at = if p.dir.is_empty() { String::new() } else { format!(" (in {})", p.dir) };
    let args: Vec<String> = p.args.iter().map(|a| if a.contains(' ') { format!("\"{a}\"") } else { a.clone() }).collect();
    format!("{} {}{at}", p.run, args.join(" "))
}

/// For the agent of the task that broke it (or, without one, of the task that delivered it).
pub fn fix_message(d: &Deal, base: &str) -> String {
    let how = match &d.proof {
        Some(p) => format!(
            "The test that shows it: `{}`, in {}. In {base} now it fails:\n{}\n\nBring {base} into your branch, make this test pass again without changing what it checks, and commit.",
            command(p),
            p.file,
            d.said
        ),
        None => "They looked at your screenshot and it is not right. Fix it, commit, and send a new one with `raya plan prove` (\"look\"; the format is in `raya plan guide`).".into(),
    };
    let from = if d.broke.is_some() { "Your change broke something agreed earlier in this project" } else { "Something agreed in this project does not hold" };
    format!("[Raya] {from}: \"{}\" (plan \"{}\"). {how} If the two things cannot both be true, do not change the test: tell the user why.", d.text, d.plan)
}

/// For the agent of the task that delivered it.
pub fn prove_message(d: &Deal) -> String {
    let why = match (&d.proof, d.check) {
        (Some(p), Check::Changed) => format!("its test (\"{}\", in {}) is not the one Raya saw failing and passing: it was changed or removed since", p.name, p.file),
        _ => "no test fails when it stops being true".into(),
    };
    format!("[Raya] The user wants a proof of what was agreed: \"{}\". Today {why}. Run `raya plan guide` for how `raya plan prove` works, write or fix the test in your branch, prove it and commit.", d.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ran(ok: bool, text: &str) -> Ran {
        Ran { ok, text: text.into(), timed_out: false }
    }
    fn proof(name: &str) -> Proof {
        Proof { run: "npm test --".into(), name: name.into(), file: "a.test.ts".into(), ..Default::default() }
    }
    const RED: &str = "test cart::clears ... FAILED\n\n---- cart::clears stdout ----\nthread 'cart::clears' panicked at src/cart.rs:9:\nassertion `left == right` failed\n  left: 1\n right: 0\n";

    #[test]
    fn only_a_test_that_ran_and_failed_is_red() {
        let Saw::Fail(why) = saw(&ran(false, RED), "cart::clears") else { panic!() };
        assert!(why.starts_with("thread 'cart::clears' panicked") && why.contains("left: 1"));
        for out in [
            "error[E0425]: cannot find function `clears`\nerror: could not compile `shop`",
            "FAIL cart.test.ts\nError: Failed to resolve import \"./clears\"",
            "sh: 1: vitest: command not found\nclears",
            "Tests: 1 failed\n  another thing",
        ] {
            assert!(matches!(saw(&ran(false, out), "clears"), Saw::NotRun(_)), "{out}");
        }
        // What it expected, without the runner's own trace.
        let node = "not ok 1 - expired\n  ---\n  name: 'AssertionError'\n  expected: 100\n  actual: 90\n  stack: |-\n    Test.run (node:internal/test_runner/test:1047:25)\n";
        assert_eq!(saw(&ran(false, node), "expired"), Saw::Fail("name: 'AssertionError'\nexpected: 100\nactual: 90".into()));
        // A test about syntax errors may print one.
        assert!(matches!(saw(&ran(false, " × clears\n   SyntaxError: expected 1"), "clears"), Saw::Fail(_)));
        assert!(matches!(saw(&ran(false, "\u{1b}[31m × cle\u{1b}[0mars\u{1b}[39m"), "clears"), Saw::Fail(_)));
        assert!(matches!(saw(&Ran { timed_out: true, ..ran(false, RED) }, "cart::clears"), Saw::NotRun(_)));
    }

    #[test]
    fn a_run_that_found_no_test_is_not_green() {
        for out in ["running 0 tests\ntest result: ok. 0 passed; 0 failed; 12 filtered out", "Test Files  1 skipped (1)\n Tests  3 skipped (3)", "ok  shop 0.1s [no tests to run]", "# tests 0\n# pass 0"] {
            assert!(matches!(saw(&ran(true, out), "clears"), Saw::NotRun(_)), "{out}");
        }
        for out in ["running 0 tests\ntest result: ok. 0 passed\nrunning 1 test\ntest result: ok. 1 passed", " Tests  1 passed | 2 skipped (3)", "# pass 1", "", "ok  shop 0.1s"] {
            assert!(matches!(saw(&ran(true, out), "clears"), Saw::Pass(_)), "{out}");
        }
    }

    #[test]
    fn a_test_is_told_apart_from_the_rest_of_its_file() {
        let rust = "fn clears() {}\n\nmod tests {\n    #[test]\n    fn it_clears() {\n        assert!(x);\n\n        clears();\n    }\n\n    #[test]\n    fn other() {}\n}\n";
        assert_eq!(test_text(rust, "cart::tests::it_clears"), "    fn it_clears() {\n        assert!(x);\n\n        clears();\n    }");
        assert_eq!(test_text(rust, "clears"), "fn clears() {}");
        let js = "describe('cart', () => {\n  it('clears it', () => {\n    expect(1).toBe(1);\n  });\n  it('b', () => {});\n});";
        assert_eq!(test_text(js, "cart > clears it"), "  it('clears it', () => {\n    expect(1).toBe(1);\n  });");
        let py = "def test_a():\n    assert 1\n\ndef test_b():\n    assert 2\n";
        assert_eq!(test_text(py, "tests/a.py::test_a[x]"), "def test_a():\n    assert 1");
        assert_eq!(test_text("  whole\n", "nowhere"), "whole");
        assert_eq!(mark("a\n  b\r\n"), mark("  a\n\nb"));
        assert_ne!(mark("a"), mark("b"));
    }

    #[test]
    fn proven_means_red_then_green_with_the_same_test() {
        let mut d = Deal::default();
        let p = proof("clears");
        let (red, green) = (|| Saw::Fail("1".into()), || Saw::Pass("ok".into()));
        assert!(d.record(&p, "t1".into(), green()).starts_with("PASSES"));
        assert!(!d.proven(), "a test nobody saw failing proves nothing");
        assert!(d.record(&p, "t1".into(), red()).starts_with("RED"));
        assert!(d.record(&p, "t1".into(), Saw::NotRun("x".into())).starts_with("NOT RUN"));
        assert!(d.record(&p, "t2".into(), green()).contains("edited"), "the test was made to pass");
        assert!(!d.proven());
        d.record(&p, "t2".into(), red());
        assert!(d.record(&p, "t2".into(), green()).starts_with("PROVEN"));
        assert!(d.proven() && d.state() == State::Holds);
        // Rewritten and proven again: the base branch may still have the one from before.
        d.record(&p, "t3".into(), red());
        assert!(!d.proven());
        d.record(&p, "t3".into(), green());
        d.landed = true;
        for test in ["t2", "t3"] {
            d.judge("c", Some(test), Saw::Pass(String::new()));
            assert_eq!(d.check, Check::Holds, "{test}");
        }
        d.judge("c", Some("t1"), Saw::Pass(String::new()));
        assert_eq!(d.check, Check::Changed);
    }

    fn proven(text: &str) -> Deal {
        let mut d = Deal { landed: true, ..Default::default() };
        d.record(&proof("clears"), text.into(), Saw::Fail(String::new()));
        d.record(&proof("clears"), text.into(), Saw::Pass(String::new()));
        d
    }

    #[test]
    fn nobody_is_accused_without_cause() {
        let fail = || Saw::Fail("total 90".into());
        let mut d = proven("t");
        assert!(d.to_check("c1"));
        d.judge("c1", Some("t"), fail());
        assert_eq!(d.state(), State::Unsure, "it never held there: the folder may be what differs");
        d.judge("c2", Some("t"), Saw::Pass(String::new()));
        assert_eq!((d.state(), d.held.as_str(), d.to_check("c2")), (State::Holds, "c2", false));
        d.judge("c3", Some("t"), Saw::NotRun("does not build".into()));
        assert_eq!(d.state(), State::Unsure);
        d.judge("c4", Some("other"), fail());
        assert_eq!(d.state(), State::Changed, "the test changed: a new proof, not an accusation");
        d.judge("c5", None, Saw::NotRun(String::new()));
        assert_eq!(d.state(), State::Changed);
        d.judge("c6", Some("t"), fail());
        assert_eq!((d.state(), d.held.as_str(), d.said.as_str()), (State::Broken, "c2", "total 90"));
        d.sent = Some("a".into());
        assert_eq!(d.state(), State::Sent);
        d.judge("c7", Some("t"), Saw::Pass(String::new()));
        assert_eq!((d.state(), d.sent), (State::Holds, None));
    }

    #[test]
    fn what_only_eyes_can_judge_waits_for_the_user() {
        let mut d = Deal { look: Some(Look { file: "x.png".into(), ok: None }), ..Default::default() };
        assert_eq!(d.state(), State::Look);
        d.look.as_mut().unwrap().ok = Some(true);
        assert_eq!(d.state(), State::Seen);
        d.look.as_mut().unwrap().ok = Some(false);
        assert_eq!(d.state(), State::Broken);
        d.retired = true;
        assert_eq!(d.state(), State::Retired);
    }

    #[test]
    fn the_search_names_the_commit_that_broke_each_one() {
        let line: Vec<String> = (0..9).map(|n| n.to_string()).collect();
        let line: Vec<&str> = line.iter().map(String::as_str).collect();
        // Deal 0 broke at commit 6, deal 1 at 2, deal 2 at the last one; deal 3 cannot be told.
        let at = [6, 2, 8];
        let mut runs = 0;
        let mut out = HashMap::new();
        let mut fails = |c: &str, who: &[usize]| {
            runs += 1;
            who.iter().map(|i| at.get(*i).map(|b| c.parse::<i32>().unwrap() >= *b)).collect()
        };
        search(&line, &[0, 1, 2, 3], &mut fails, &mut out);
        assert_eq!((out.len(), &*out[&0], &*out[&1], &*out[&2]), (3, "6", "2", "8"));
        assert!(runs < 9, "{runs}");
    }

    fn state() -> AppState {
        serde_json::from_value(serde_json::json!({ "plans": [
            { "id": "p", "project_id": "shop", "title": "Cupom", "ask": "x", "skill": "mergulho", "lang": "pt", "agent": "claude", "lead": "lead", "created_at": 1, "phase": "running",
              "tasks": [{ "key": "a", "title": "A", "proofs": ["Cupom vencido avisa.", "Desconta"], "task_id": "ta" }, { "key": "b", "title": "B", "proofs": ["Antigo"], "task_id": "tb", "landed": true }] }
        ] }))
        .unwrap()
    }

    #[test]
    fn a_plan_leaves_its_deals_behind() {
        let mut st = state();
        follow_plan(&mut st, "p", "c0");
        follow_plan(&mut st, "p", "c1");
        assert_eq!(st.deals.iter().map(|d| (d.text.as_str(), d.since.as_str())).collect::<Vec<_>>(), [("Cupom vencido avisa.", "c0"), ("Desconta", "c0")]);
        assert!(find(&mut st.deals, "ta", "cupom vencido avisa").is_some() && find(&mut st.deals, "tb", "Desconta").is_none());
        st.deals[1].landed = true;
        st.plans[0].tasks[0].proofs = vec!["Outra".into()];
        follow_plan(&mut st, "p", "c1");
        assert_eq!(st.deals.iter().map(|d| d.text.as_str()).collect::<Vec<_>>(), ["Desconta", "Outra"], "what was delivered stays");
        // The tasks and the plan are deleted: what is in the base branch still counts.
        st.plans.clear();
        forget_task(&mut st);
        assert_eq!(st.deals.iter().map(|d| d.text.as_str()).collect::<Vec<_>>(), ["Desconta"]);
    }

    #[test]
    fn a_command_runs_only_after_the_users_yes() {
        let mut st = AppState::default();
        assert!(!allowed(&mut st, "p", "npm test") && !allowed(&mut st, "p", "npm test"));
        assert_eq!(st.allowed.len(), 1);
        allow(&mut st, "p", "npm test");
        assert!(allowed(&mut st, "p", "npm test") && !allowed(&mut st, "q", "npm test") && !allowed(&mut st, "p", "npm test; x"));
    }

    #[test]
    fn a_proof_stays_inside_the_project() {
        let one = |file: &str| read_shown(&serde_json::json!({ "proofs": [{ "proof": "x", "run": " npm  test ", "name": "n", "file": file, "in": "./web/" }] }).to_string());
        let p = one("./web/a.test.ts").unwrap().remove(0).test;
        assert_eq!((p.run.as_str(), p.file.as_str(), p.dir.as_str()), ("npm test", "web/a.test.ts", "web"));
        for bad in ["../a", "/etc/passwd", "C:\\a", "a/../../b", ""] {
            assert!(one(bad).is_err(), "{bad}");
        }
        assert!(read_shown(r#"{"proofs":[{"proof":"x","look":"/tmp/a.png"}]}"#).is_ok());
    }
}
