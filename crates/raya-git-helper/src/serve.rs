//! The helper at work: one thread reads requests, up to `PARALLEL` threads run them, and one
//! more ends those that take too long.

use raya_git_helper::{Answer, Ask, Fail, Reply, Request, PARALLEL, PROTOCOL};
use std::collections::{HashMap, VecDeque};
use std::io::{BufReader, Read};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Lists are cut here (a build folder nobody ignored can have a million files).
const MAX_LIST: usize = 16 << 20;
/// Diffs are shown up to 400 000 bytes; a little more tells Raya there was more.
const MAX_DIFF: usize = 400_000 + 4096;
/// How long git has to leave on its own before it is killed.
const GRACE: Duration = Duration::from_millis(500);

#[derive(Default)]
struct State {
    queue: VecDeque<(u64, u64, Ask)>,
    /// Waiting or running.
    jobs: HashMap<u64, Job>,
    workers: usize,
    idle: usize,
}

#[derive(Default)]
struct Job {
    /// When it started, the moment it has to be over by.
    deadline: Option<Instant>,
    /// The git running for it now (its process group has the same number).
    git: Option<i32>,
    /// It was told to stop, and why.
    stop: Option<Fail>,
    kill_at: Option<Instant>,
}

impl Job {
    /// Asks its git to leave. git removes its lock files when asked, and not when killed.
    fn stop(&mut self, why: Fail) {
        if self.stop.is_none() {
            self.stop = Some(why);
            self.signal(libc::SIGTERM);
            self.kill_at = Some(Instant::now() + GRACE);
        }
    }

    fn signal(&self, signal: i32) {
        if let Some(group) = self.git {
            // SAFETY: plain system call. The group is this job's: `git` is cleared, under the
            // same lock, before the process is collected and its number can be used again.
            unsafe { libc::kill(-group, signal) };
        }
    }
}

struct Helper {
    state: Mutex<State>,
    /// Something new in the queue.
    work: Condvar,
    /// Deadlines changed.
    clock: Condvar,
    out: Mutex<std::io::Stdout>,
}

pub fn run() {
    // Not in the folder Raya was started from: it could not be removed or unmounted.
    let _ = std::env::set_current_dir("/");
    let helper = Arc::new(Helper { state: Default::default(), work: Condvar::new(), clock: Condvar::new(), out: Mutex::new(std::io::stdout()) });
    helper.reply(&Reply::Hello { protocol: PROTOCOL, version: env!("CARGO_PKG_VERSION").into() });
    let clock = helper.clone();
    thread(move || clock.watch_deadlines());
    let mut from = BufReader::new(std::io::stdin());
    let code = loop {
        match Request::read(&mut from) {
            Ok(Some(Request::Do { id, limit_ms, ask })) => helper.queue(id, limit_ms, ask),
            Ok(Some(Request::Cancel { id })) => helper.cancel(id),
            // Raya closed, or was ended: nobody is left to answer.
            Ok(None) => break 0,
            Err(e) => {
                eprintln!("{}: {e}", raya_git_helper::NAME);
                break 2;
            }
        }
    };
    helper.leave(code);
}

fn thread(run: impl FnOnce() + Send + 'static) {
    std::thread::Builder::new().stack_size(256 * 1024).spawn(run).expect("a thread");
}

impl Helper {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn reply(&self, reply: &Reply) {
        let written = reply.write(&mut *self.out.lock().unwrap_or_else(|e| e.into_inner()));
        if written.is_err() {
            self.leave(0);
        }
    }

    fn leave(&self, code: i32) -> ! {
        let mut state = self.state();
        state.queue.clear();
        state.jobs.values_mut().for_each(|j| j.stop(Fail::Cancelled));
        let running = state.jobs.values().any(|j| j.git.is_some());
        drop(state);
        if running {
            std::thread::sleep(GRACE);
            self.state().jobs.values().for_each(|j| j.signal(libc::SIGKILL));
        }
        std::process::exit(code)
    }

    fn queue(self: &Arc<Self>, id: u64, limit_ms: u64, ask: Ask) {
        let mut state = self.state();
        state.jobs.insert(id, Job::default());
        state.queue.push_back((id, limit_ms, ask));
        if state.idle < state.queue.len() && state.workers < PARALLEL {
            state.workers += 1;
            let me = self.clone();
            thread(move || me.work());
        }
        drop(state);
        self.work.notify_one();
    }

    fn cancel(&self, id: u64) {
        if let Some(job) = self.state().jobs.get_mut(&id) {
            job.stop(Fail::Cancelled);
        }
        self.clock.notify_one();
    }

    fn work(&self) {
        loop {
            let mut state = self.state();
            let (id, limit_ms, ask) = loop {
                if let Some(next) = state.queue.pop_front() {
                    break next;
                }
                state.idle += 1;
                state = self.work.wait(state).unwrap_or_else(|e| e.into_inner());
                state.idle -= 1;
            };
            if let Some(job) = state.jobs.get_mut(&id) {
                job.deadline = Some(Instant::now() + Duration::from_millis(limit_ms));
            }
            drop(state);
            self.clock.notify_one();
            let answer = Look { helper: self, id, path: ask.path() }.answer(&ask);
            let stopped = self.state().jobs.remove(&id).and_then(|j| j.stop);
            // Stopped: what git had said by then is half an answer.
            let answer = match stopped {
                Some(why) => Err((why, String::new())),
                None => answer,
            };
            self.reply(&Reply::Done { id, answer });
        }
    }

    /// Ends what is past its time. Sleeps for as long as nothing runs.
    fn watch_deadlines(&self) {
        let mut state = self.state();
        loop {
            let now = Instant::now();
            let mut next: Option<Instant> = None;
            for job in state.jobs.values_mut() {
                if job.stop.is_none() && job.deadline.is_some_and(|d| d <= now) {
                    job.stop(Fail::TimedOut);
                }
                if job.kill_at.is_some_and(|k| k <= now) {
                    job.signal(libc::SIGKILL);
                    job.kill_at = None;
                }
                let due = if job.stop.is_some() { job.kill_at } else { job.deadline };
                next = [next, due].into_iter().flatten().min();
            }
            state = match next {
                Some(at) => self.clock.wait_timeout(state, at.saturating_duration_since(now)).unwrap_or_else(|e| e.into_inner()).0,
                None => self.clock.wait(state).unwrap_or_else(|e| e.into_inner()),
            };
        }
    }
}

/// One request being answered.
struct Look<'a> {
    helper: &'a Helper,
    id: u64,
    path: &'a str,
}

type Said = Result<Vec<u8>, (Fail, String)>;

impl Look<'_> {
    fn answer(&self, ask: &Ask) -> Answer {
        if !self.path.starts_with('/') {
            return Err((Fail::Refused, "the folder must be a full path".into()));
        }
        match Path::new(self.path).metadata() {
            Ok(m) if m.is_dir() => {}
            Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => return Err((Fail::Git, e.to_string())),
            _ => return Err((Fail::Gone, String::new())),
        }
        match ask {
            Ask::Changes { base, .. } => {
                let from = self.start_of(base)?;
                Ok(vec![
                    self.git(&["-c", "core.quotepath=off", "diff", "--numstat", &from, "--"], MAX_LIST)?,
                    self.git(&["-c", "core.quotepath=off", "status", "--porcelain=v1", "-uall"], MAX_LIST)?,
                ])
            }
            Ask::Diff { base, prefix, .. } => {
                let from = self.start_of(base)?;
                let (src, dst) = (format!("--src-prefix=a/{prefix}"), format!("--dst-prefix=b/{prefix}"));
                Ok(vec![self.git(&["-c", "core.quotepath=off", "diff", "--no-color", &src, &dst, &from, "--"], MAX_DIFF)?])
            }
            Ask::Branches { .. } => Ok(vec![self.git(&["branch", "--sort=-committerdate", "--format=%(refname:short)"], MAX_LIST)?]),
            Ask::Behind { base, branches, .. } => {
                self.repository()?;
                name(base)?;
                let mut lines = String::new();
                for b in branches.iter().filter(|b| name(b).is_ok()) {
                    match self.git(&["rev-list", "--left-right", "--count", &format!("{b}...{base}"), "--"], MAX_LIST) {
                        Ok(n) => lines += &format!("{}\t{b}\n", String::from_utf8_lossy(&n).trim()),
                        Err((Fail::Git, _)) => {}
                        Err(e) => return Err(e),
                    }
                }
                Ok(vec![lines.into_bytes()])
            }
            Ask::IsAncestor { a, b, .. } => {
                let (a, b) = (self.commit(a)?, self.commit(b)?);
                match self.git(&["merge-base", "--is-ancestor", &a, &b], MAX_LIST) {
                    Ok(_) => Ok(vec![b"y".to_vec()]),
                    // It says no with an exit code and not a word.
                    Err((Fail::Git, said)) if said.is_empty() => Ok(vec![b"n".to_vec()]),
                    Err(e) => Err(e),
                }
            }
            Ask::CommitOf { name, .. } => Ok(vec![self.commit(name)?.into_bytes()]),
            Ask::TopLevel { .. } => self.git(&["rev-parse", "--show-toplevel"], MAX_LIST).map(|t| vec![t]).map_err(|e| match e {
                (Fail::Git, _) => (Fail::NotARepository, String::new()),
                other => other,
            }),
            Ask::CurrentBranch { .. } => Ok(vec![self.git(&["rev-parse", "--abbrev-ref", "HEAD"], MAX_LIST)?]),
            Ask::SubRepos { .. } => self.sub_repos(),
        }
    }

    fn repository(&self) -> Result<(), (Fail, String)> {
        match self.git(&["rev-parse", "--is-inside-work-tree"], MAX_LIST) {
            Err((Fail::Git, said)) if !said.starts_with(NO_GIT) => Err((Fail::NotARepository, said)),
            other => other.map(|_| ()),
        }
    }

    /// Where the work in this checkout began: the last commit it shares with `base`.
    fn start_of(&self, base: &str) -> Result<String, (Fail, String)> {
        self.repository()?;
        name(base)?;
        match self.git(&["merge-base", base, "HEAD"], MAX_LIST) {
            Ok(commit) => Ok(String::from_utf8_lossy(&commit).trim().to_string()),
            Err((Fail::Git, _)) => Ok(base.to_string()),
            Err(e) => Err(e),
        }
    }

    fn commit(&self, of: &str) -> Result<String, (Fail, String)> {
        name(of)?;
        let commit = self.git(&["rev-parse", "--verify", "--quiet", &format!("{of}^{{commit}}")], MAX_LIST)?;
        Ok(String::from_utf8_lossy(&commit).trim().to_string())
    }

    fn sub_repos(&self) -> Answer {
        let entries = Path::new(self.path).read_dir().map_err(|e| (Fail::Git, e.to_string()))?;
        let mut lines = Vec::new();
        for dir in entries.flatten().map(|e| e.path()) {
            let Some(folder) = dir.file_name().and_then(|n| n.to_str()) else { continue };
            if folder.starts_with('.') || folder == "node_modules" || folder.contains(['\t', '\n']) || !dir.join(".git").exists() {
                continue;
            }
            let Some(path) = dir.to_str() else { continue };
            match (Look { path, ..*self }).git(&["rev-parse", "--abbrev-ref", "HEAD"], MAX_LIST) {
                Ok(branch) => lines.extend([folder.as_bytes(), b"\t", branch.trim_ascii(), b"\n"].concat()),
                Err((Fail::Git, _)) => {}
                Err(e) => return Err(e),
            }
        }
        Ok(vec![lines])
    }

    /// Runs git in this folder. Its output is cut at `max` bytes.
    fn git(&self, args: &[&str], max: usize) -> Said {
        use std::os::unix::process::CommandExt;
        let mut cmd = Command::new("git");
        cmd.args(args).current_dir(self.path).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        // Looking must not get in the way of the agent's own git: no lock on the index, and
        // nothing asked of anyone.
        cmd.env("GIT_OPTIONAL_LOCKS", "0").env("GIT_TERMINAL_PROMPT", "0");
        // A group of its own, so what git starts ends with it.
        cmd.process_group(0);
        #[cfg(target_os = "linux")]
        // SAFETY: only a system call between fork and exec.
        unsafe {
            // If the helper itself is killed, its git goes too.
            cmd.pre_exec(|| {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM);
                Ok(())
            });
        }
        let mut child = {
            // Started and written down in one step: a stop coming now finds it.
            let mut state = self.helper.state();
            let job = state.jobs.get_mut(&self.id).ok_or((Fail::Cancelled, String::new()))?;
            if let Some(why) = job.stop {
                return Err((why, String::new()));
            }
            let child = cmd.spawn().map_err(|e| (Fail::Git, format!("{NO_GIT}: {e}")))?;
            job.git = Some(child.id() as i32);
            child
        };
        let (mut out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
        let errors = std::thread::Builder::new().stack_size(128 * 1024).spawn(move || {
            let mut said = Vec::new();
            let _ = err.by_ref().take(4096).read_to_end(&mut said);
            let _ = std::io::copy(&mut err, &mut std::io::sink());
            said
        });
        let mut text = Vec::new();
        let _ = out.by_ref().take(max as u64).read_to_end(&mut text);
        let cut = text.len() == max;
        if cut {
            if let Some(job) = self.helper.state().jobs.get(&self.id) {
                job.signal(libc::SIGTERM);
            }
        }
        drop(out);
        let status = loop {
            let mut state = self.helper.state();
            match child.try_wait() {
                Ok(None) => {}
                done => {
                    if let Some(job) = state.jobs.get_mut(&self.id) {
                        job.git = None;
                        if let Some(why) = job.stop {
                            return Err((why, String::new()));
                        }
                    }
                    break done;
                }
            }
            drop(state);
            std::thread::sleep(Duration::from_millis(1));
        };
        let said = errors.ok().and_then(|t| t.join().ok()).unwrap_or_default();
        match status {
            Ok(Some(s)) if s.success() || cut => Ok(text),
            _ => Err((Fail::Git, String::from_utf8_lossy(&said).trim().to_string())),
        }
    }
}

const NO_GIT: &str = "could not run git";

/// A branch or commit name as an argument: never something git would take for an option.
fn name(n: &str) -> Result<(), (Fail, String)> {
    if n.is_empty() || n.starts_with('-') || n.chars().any(char::is_control) {
        return Err((Fail::Refused, "not a branch or commit name".into()));
    }
    Ok(())
}
