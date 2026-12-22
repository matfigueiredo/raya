//! What Raya was doing when it stopped. Every process Raya starts is written to
//! `processes.log` in the data folder: a line before it is created (so it is there even if
//! Raya is ended at that very moment), one with its process id, and one when it ends. A small
//! watcher (`raya-desktop.exe --watch`, Windows only) adds when Raya itself ended and with
//! which exit code. After an unexpected end, the next start puts the last lines together in
//! `last-close.txt`. Nothing leaves this computer.
//!
//! Never written: arguments, prompts, paths, file contents, environment variables. A program
//! goes in by its file name, and what it was started for by a name from Raya's own code
//! (`&'static str`), so nothing the user typed can end up here.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const LOG: &str = "processes.log";
const OLD: &str = "processes.old.log";
/// There while Raya runs, taken away by a normal close. Found at the start: Raya was ended.
const RUNNING: &str = "running";
const REPORT: &str = "last-close.txt";
/// The log is at most two files of this size.
const MAX: u64 = 256 * 1024;
/// How many of the last lines go into the report.
const REPORT_LINES: usize = 60;

pub struct Journal {
    dir: PathBuf,
    file: Mutex<Option<(File, u64)>>,
    next: AtomicU64,
}

static CURRENT: OnceLock<Journal> = OnceLock::new();

/// Starts the log in `dir`. Called once, when the app opens. Some: the last run did not close
/// normally.
pub fn open(dir: &Path, version: &str) -> Option<Unexpected> {
    let (journal, unexpected) = Journal::open(dir, version);
    let _ = CURRENT.set(journal);
    unexpected
}

/// Raya is closing on its own (`why`: the window was closed, an update...).
pub fn close(why: &'static str) {
    if let Some(j) = CURRENT.get() {
        j.close(why);
    }
}

/// A close that was announced and did not happen (an update that failed to start).
pub fn still_open() {
    if let Some(j) = CURRENT.get().filter(|j| !j.dir.join(RUNNING).exists()) {
        j.mark_running();
        j.line("note", "still open");
    }
}

/// Raya is about to end a process it started. Written because the processes Raya ends and the
/// unexplained closes share exit code 1.
pub fn killing(op: &'static str, pid: Option<u32>) {
    if let Some(j) = CURRENT.get() {
        j.line("kill", &format!("pid={}  {op}", pid.map_or("?".into(), |p| p.to_string())));
    }
}

/// The git helper is being asked something (no process is created on this side for it).
pub fn asking(op: &'static str) {
    if let Some(j) = CURRENT.get() {
        j.line("ask", op);
    }
}

/// A process being started: written down now, before it exists.
pub fn starting(program: &str, op: &'static str) -> Entry {
    let id = CURRENT.get().map(|j| j.starting(program, op));
    Entry { id, at: Instant::now() }
}

/// The lines of one process in the log.
#[derive(Clone, Copy)]
pub struct Entry {
    id: Option<u64>,
    at: Instant,
}

impl Entry {
    pub fn started(&self, pid: Option<u32>) {
        if let (Some(j), Some(id), Some(pid)) = (CURRENT.get(), self.id, pid) {
            j.line("pid", &format!("#{id}  pid={pid}"));
        }
    }

    /// `code`: None when the system does not say (ended by a signal on Linux).
    pub fn ended(&self, code: Option<i32>) {
        if let (Some(j), Some(id)) = (CURRENT.get(), self.id) {
            let code = code.map_or("?".into(), |c| c.to_string());
            j.line("end", &format!("#{id}  code={code}  {}ms", self.at.elapsed().as_millis()));
        }
    }

    /// The system refused to create it.
    pub fn failed(&self, e: &std::io::Error) {
        self.not_started(e.raw_os_error());
    }

    pub fn not_started(&self, os_error: Option<i32>) {
        if let (Some(j), Some(id)) = (CURRENT.get(), self.id) {
            j.line("fail", &format!("#{id}  error={}", os_error.map_or("?".into(), |c| c.to_string())));
        }
    }
}

/// `Command::spawn`, written down.
pub fn spawn(op: &'static str, cmd: &mut Command) -> std::io::Result<(Child, Entry)> {
    let entry = starting(&cmd.get_program().to_string_lossy(), op);
    match cmd.spawn() {
        Ok(child) => {
            entry.started(Some(child.id()));
            Ok((child, entry))
        }
        Err(e) => {
            entry.failed(&e);
            Err(e)
        }
    }
}

/// `Command::output`, written down.
pub fn output(op: &'static str, cmd: &mut Command) -> std::io::Result<Output> {
    let (child, entry) = spawn(op, cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()))?;
    let out = child.wait_with_output();
    entry.ended(out.as_ref().ok().and_then(|o| o.status.code()));
    out
}

/// The last run ended without closing.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
pub struct Unexpected {
    /// When it ended, as the watcher saw it (UTC). None: the watcher was ended too.
    pub at: Option<String>,
    /// The exit code the watcher saw.
    pub code: Option<u32>,
    /// The last process Raya started ("wsl.exe, git changes") and when.
    pub last: Option<String>,
    /// The report's path.
    pub report: String,
}

impl Journal {
    fn open(dir: &Path, version: &str) -> (Self, Option<Unexpected>) {
        let _ = std::fs::create_dir_all(dir);
        let before = std::fs::read_to_string(dir.join(RUNNING)).ok();
        let unexpected = before.filter(|b| !ended_with_the_session(b)).and_then(|b| report(dir, &b));
        let journal = Journal { dir: dir.to_path_buf(), file: Mutex::new(None), next: AtomicU64::new(1) };
        journal.line("open", &format!("raya {version}  pid={}", std::process::id()));
        let _ = std::fs::write(dir.join(RUNNING), running(version));
        (journal, unexpected)
    }

    fn mark_running(&self) {
        let _ = std::fs::write(self.dir.join(RUNNING), running(env!("CARGO_PKG_VERSION")));
    }

    fn close(&self, why: &str) {
        if std::fs::remove_file(self.dir.join(RUNNING)).is_ok() {
            self.line("close", why);
        }
    }

    fn starting(&self, program: &str, op: &str) -> u64 {
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        // The file name only: a full path may hold the user's name.
        let program = program.rsplit(['/', '\\']).next().unwrap_or("?");
        self.line("start", &format!("#{id}  {program}  {op}"));
        id
    }

    /// Straight to the system on every line, with nothing kept in Raya: what was written
    /// stays when Raya is ended.
    fn line(&self, what: &str, rest: &str) {
        let line = format!("{}  {what:<5}  {rest}\n", stamp(SystemTime::now()));
        let mut file = self.file.lock().unwrap_or_else(|e| e.into_inner());
        if file.as_ref().is_some_and(|(_, size)| size + line.len() as u64 > MAX) {
            // Closed first: Windows does not rename a file that is open.
            *file = None;
            let _ = std::fs::rename(self.dir.join(LOG), self.dir.join(OLD));
        }
        if file.is_none() {
            let Ok(f) = OpenOptions::new().create(true).append(true).open(self.dir.join(LOG)) else { return };
            let size = f.metadata().map(|m| m.len()).unwrap_or(0);
            *file = Some((f, size));
        }
        if let Some((f, size)) = file.as_mut() {
            if f.write_all(line.as_bytes()).is_ok() {
                *size += line.len() as u64;
            }
        }
    }
}

/// What the `running` file says: this process, and the login it belongs to.
fn running(version: &str) -> String {
    format!("pid={}\nversion={version}\nsession={}\n", std::process::id(), session())
}

/// On Linux a logout or a shutdown may end Raya without a word, which is not a crash: the
/// computer's start and the login are remembered. Windows tells the window, and it closes.
fn session() -> String {
    if !cfg!(target_os = "linux") {
        return String::new();
    }
    let boot = std::fs::read_to_string("/proc/sys/kernel/random/boot_id").unwrap_or_default();
    format!("{}/{}", boot.trim(), std::env::var("XDG_SESSION_ID").unwrap_or_default())
}

fn field<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('='))
}

fn ended_with_the_session(running: &str) -> bool {
    field(running, "session").is_some_and(|s| s != session())
}

/// Puts the last lines of a run that did not close into `last-close.txt`.
fn report(dir: &Path, running: &str) -> Option<Unexpected> {
    let pid = field(running, "pid")?;
    let read = |name: &str| std::fs::read(dir.join(name)).map(|b| String::from_utf8_lossy(&b).to_string()).unwrap_or_default();
    let all = read(OLD) + &read(LOG);
    let mut lines: Vec<&str> = all.lines().collect();
    // From where that run opened, when the log still reaches back that far.
    if let Some(from) = lines.iter().rposition(|l| what(l) == "open" && l.ends_with(&format!("pid={pid}"))) {
        lines.drain(..from);
    }
    let exit = lines.iter().rev().find(|l| what(l) == "exit" && l.split_whitespace().any(|w| w == format!("pid={pid}")));
    let last = lines.iter().rev().find(|l| what(l) == "start");
    // Started and never seen to end: what was running at that moment.
    let id = |l: &str| l.split_whitespace().nth(2).unwrap_or("").to_string();
    let ended: std::collections::HashSet<String> = lines.iter().filter(|l| matches!(what(l), "end" | "fail")).map(|l| id(l)).collect();
    let alive: Vec<&str> = lines.iter().filter(|l| what(l) == "start" && !ended.contains(&id(l))).copied().collect();

    let path = dir.join(REPORT);
    let mut text = format!("Raya {} ended without closing (process {pid}). Times are UTC.\n\n", field(running, "version").unwrap_or("?"));
    text += &match exit {
        Some(l) => format!("Seen by the watcher:\n{l}\n\n"),
        None => "The watcher saw nothing (it was ended too, or there is none on this system). The last line below is the last sign of life.\n\n".into(),
    };
    text += &format!("Last process started:\n{}\n\n", last.copied().unwrap_or("none"));
    text += &format!("Still running at that moment:\n{}\n\n", if alive.is_empty() { "none".into() } else { alive[alive.len().saturating_sub(REPORT_LINES)..].join("\n") });
    text += &format!("Last lines:\n{}\n", lines[lines.len().saturating_sub(REPORT_LINES)..].join("\n"));
    std::fs::write(&path, text).ok()?;

    let told = |l: &&str| l.split_whitespace().next().unwrap_or("").to_string();
    Some(Unexpected {
        at: exit.map(told),
        code: exit.and_then(|l| l.split_whitespace().find_map(|w| w.strip_prefix("code="))?.parse().ok()),
        last: last.map(|l| {
            let name = l.splitn(4, "  ").nth(3).unwrap_or("").replace("  ", ", ");
            format!("{name} ({})", told(l))
        }),
        report: path.display().to_string(),
    })
}

/// The kind of a log line: its second word.
fn what(line: &str) -> &str {
    line.split_whitespace().nth(1).unwrap_or("")
}

/// `2026-12-22T19:16:17.123Z`.
fn stamp(at: SystemTime) -> String {
    let since = at.duration_since(UNIX_EPOCH).unwrap_or_default();
    let secs = since.as_secs();
    let (days, rest) = ((secs / 86400) as i64, secs % 86400);
    // Days since 1970 to a calendar date, counting years from March (so a leap day is last).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{:03}Z", rest / 3600, rest / 60 % 60, rest % 60, since.subsec_millis())
}

/// The argument that makes Raya's program a watcher: `raya-desktop.exe --watch <pid> <data folder>`.
#[cfg(windows)]
pub const WATCH: &str = "--watch";

/// Starts the watcher for this process: Raya's own program again, with no window.
#[cfg(windows)]
pub fn start_watcher(dir: &Path) -> std::io::Result<()> {
    let mut cmd = crate::exec::hidden(Command::new(std::env::current_exe()?));
    cmd.arg(WATCH).arg(std::process::id().to_string()).arg(dir);
    // Nobody waits for it: it outlives this process, by a moment.
    spawn("watcher", cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null())).map(|_| ())
}

/// The watcher itself: waits for process `pid` to end, writes when and with which code, and
/// ends. It starts nothing.
#[cfg(windows)]
pub fn watch(pid: u32, dir: &Path) {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, GetProcessTimes, OpenProcess, WaitForSingleObject, INFINITE, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    };
    // SAFETY: the handle is checked, used only here and closed once; every pointer is to a
    // local that outlives its call.
    let (code, at) = unsafe {
        let process = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return;
        }
        WaitForSingleObject(process, INFINITE);
        let mut code = 0u32;
        let known = GetExitCodeProcess(process, &mut code) != 0;
        let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut created, mut ended, mut kernel, mut user) = (zero, zero, zero, zero);
        let timed = GetProcessTimes(process, &mut created, &mut ended, &mut kernel, &mut user) != 0;
        CloseHandle(process);
        // 100 ns steps since 1601.
        let ticks = (u64::from(ended.dwHighDateTime) << 32) | u64::from(ended.dwLowDateTime);
        let unix = ticks.saturating_sub(116_444_736_000_000_000);
        let at = if timed && unix > 0 { UNIX_EPOCH + std::time::Duration::from_nanos(unix * 100) } else { SystemTime::now() };
        (known.then_some(code), at)
    };
    let code = code.map_or("?".into(), |c| c.to_string());
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(dir.join(LOG)) {
        let _ = f.write_all(format!("{}  exit   raya  pid={pid}  code={code}\n", stamp(at)).as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("raya-journal-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn dates_are_right() {
        let at = |s: u64, ms: u32| stamp(UNIX_EPOCH + Duration::new(s, ms * 1_000_000));
        assert_eq!(at(0, 0), "1970-01-01T00:00:00.000Z");
        assert_eq!(at(1_709_210_096, 7), "2024-02-29T12:34:56.007Z");
        assert_eq!(at(1_798_761_599, 999), "2026-12-31T23:59:59.999Z");
        assert_eq!(at(951_868_800, 0), "2000-03-01T00:00:00.000Z");
    }

    #[test]
    fn a_normal_close_is_not_reported() {
        let dir = folder("normal");
        let (j, before) = Journal::open(&dir, "1.0.0");
        assert_eq!(before, None);
        j.starting("git", "git status");
        j.close("window");
        assert_eq!(Journal::open(&dir, "1.0.0").1, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn an_end_without_closing_is_reported_once_closed_again() {
        let dir = folder("ended");
        let (j, _) = Journal::open(&dir, "1.0.0");
        let first = j.starting("git", "git branch");
        j.line("end", &format!("#{first}  code=0  3ms"));
        j.starting(r"C:\Users\someone\bin\wsl.exe", "git changes");
        drop(j);
        let (j, told) = Journal::open(&dir, "1.0.0");
        let told = told.expect("reported");
        assert!(told.last.as_ref().unwrap().starts_with("wsl.exe, git changes (20"), "{told:?}");
        assert_eq!((told.at, told.code), (None, None));
        let text = std::fs::read_to_string(told.report).unwrap();
        let alive = text.split("Still running at that moment:\n").nth(1).unwrap().split("\n\n").next().unwrap();
        assert!(alive.contains("git changes") && !alive.contains("git branch"), "{text}");
        assert!(!text.contains("someone"), "{text}");
        j.close("window");
        assert_eq!(Journal::open(&dir, "1.0.0").1, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_the_watcher_saw_is_in_the_report() {
        let dir = folder("watched");
        let (j, _) = Journal::open(&dir, "1.0.0");
        j.line("exit", &format!("raya  pid={}  code=1", std::process::id()));
        drop(j);
        let told = Journal::open(&dir, "1.0.0").1.unwrap();
        assert_eq!(told.code, Some(1));
        assert!(told.at.unwrap().ends_with('Z'));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn the_end_of_the_login_is_not_a_crash() {
        let dir = folder("logout");
        drop(Journal::open(&dir, "1.0.0"));
        std::fs::write(dir.join(RUNNING), "pid=1\nversion=1.0.0\nsession=another-boot/1\n").unwrap();
        assert_eq!(Journal::open(&dir, "1.0.0").1, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_log_stays_small() {
        let dir = folder("small");
        let (j, _) = Journal::open(&dir, "1.0.0");
        for _ in 0..12_000 {
            j.starting("wsl.exe", "git changes");
        }
        let size = |name: &str| std::fs::metadata(dir.join(name)).unwrap().len();
        assert!(size(LOG) <= MAX && size(OLD) <= MAX);
        // The opening line is long gone, and the report still says what came last.
        drop(j);
        assert!(Journal::open(&dir, "1.0.0").1.unwrap().last.unwrap().contains("git changes"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Run by the test below in a process of its own.
    #[test]
    #[ignore]
    #[cfg(windows)]
    fn watcher_process() {
        let pid = std::env::var("RAYA_TEST_PID").unwrap().parse().unwrap();
        watch(pid, Path::new(&std::env::var("RAYA_TEST_DIR").unwrap()));
    }

    #[test]
    #[cfg(windows)]
    fn the_watcher_writes_when_and_how_a_process_was_ended() {
        let dir = folder("watcher");
        std::fs::create_dir_all(&dir).unwrap();
        let mut victim = crate::exec::hidden(Command::new("ping")).args(["-n", "60", "127.0.0.1"]).stdout(Stdio::null()).spawn().unwrap();
        let mut watcher = Command::new(std::env::current_exe().unwrap())
            .args(["--ignored", "--exact", "journal::tests::watcher_process"])
            .env("RAYA_TEST_PID", victim.id().to_string())
            .env("RAYA_TEST_DIR", &dir)
            .stdout(Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_secs(2));
        assert!(watcher.try_wait().unwrap().is_none(), "the watcher waits");
        // TerminateProcess with code 1, as in the closes being looked into.
        victim.kill().unwrap();
        let ended = SystemTime::now();
        let _ = victim.wait();
        assert!(watcher.wait().unwrap().success());
        let text = std::fs::read_to_string(dir.join(LOG)).unwrap();
        assert!(text.contains(&format!("exit   raya  pid={}  code=1", victim.id())), "{text}");
        let near: Vec<String> = (0..4).map(|s| stamp(ended + Duration::from_secs(1) - Duration::from_secs(s))[..19].to_string()).collect();
        assert!(near.iter().any(|s| text.starts_with(s.as_str())), "{text} is not near {near:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
