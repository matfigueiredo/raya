//! Running commands on the project's side: plain processes on this machine (Windows or
//! Linux), or inside a WSL distro.

use crate::journal;
use crate::model::Location;
use anyhow::{anyhow, Result};
use std::collections::{BTreeMap, BTreeSet};
use std::process::{Command, Output};
use std::sync::{Arc, Mutex};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[cfg_attr(not(windows), allow(unused_mut))]
pub(crate) fn hidden(mut cmd: Command) -> Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

fn finish(out: Output, what: &str) -> Result<String> {
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
    } else {
        let mut err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if err.is_empty() {
            err = decode_wsl_text(&out.stdout).trim().to_string();
        }
        Err(anyhow!("{what} failed: {}", clip(&err, 600)))
    }
}

/// Keeps error text readable: a long tool message (a whole usage page, say) is cut short.
fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let cut: String = text.chars().take(max).collect();
    format!("{}…", cut.trim_end())
}

/// Whether the folder behind `loc` exists (inside WSL for WSL locations).
pub fn folder_exists(loc: &Location) -> bool {
    match loc {
        Location::Windows { path } | Location::Local { path } => std::path::Path::new(path).is_dir(),
        Location::Wsl { distro, path } => wsl_sh("folder check", distro, r#"test -d "$1""#, &[path]).is_ok(),
    }
}

/// True only when the side could be asked and the folder is not there. A WSL distro that does
/// not answer (stopped, starting up, a service timeout) is "cannot tell", not "gone": nothing
/// is forgotten or skipped on its account.
pub fn folder_gone(loc: &Location) -> bool {
    match loc {
        Location::Windows { path } | Location::Local { path } => !std::path::Path::new(path).is_dir(),
        Location::Wsl { distro, path } => wsl_sh("folder check", distro, r#"[ -d "$1" ] && echo y || echo n"#, &[path]).is_ok_and(|out| out.trim() == "n"),
    }
}

/// What a command is for, as the log of processes names it: only names from this list, never
/// the arguments themselves.
fn op_of(program: &str, args: &[&str]) -> &'static str {
    macro_rules! known {
        ($($name:literal),*) => {
            // `-c name=value` comes before git's own command.
            match args.iter().find(|a| !a.starts_with('-') && !a.contains('=')) {
                $(Some(&$name) => concat!("git ", $name),)*
                _ => "git",
            }
        };
    }
    match program {
        "git" => known!(
            "add", "branch", "checkout", "commit", "diff", "fetch", "for-each-ref", "init", "log", "merge", "merge-base", "push", "remote", "rev-list",
            "rev-parse", "status", "symbolic-ref", "worktree"
        ),
        "gh" => "GitHub pull request",
        "az" => "Azure DevOps pull request",
        "sh" => "git behind",
        "code" => "open VS Code",
        _ => "other",
    }
}

/// Runs `program args` with `cwd` as working folder, on the side `loc` points to.
pub fn run(loc: &Location, program: &str, args: &[&str]) -> Result<String> {
    let what = format!("{program} {}", args.join(" "));
    let out = match loc {
        Location::Windows { path } | Location::Local { path } => {
            let mut cmd = hidden(Command::new(program));
            cmd.args(args).current_dir(path);
            journal::output(op_of(program, args), &mut cmd)?
        }
        Location::Wsl { distro, path } => {
            let mut cmd = hidden(Command::new("wsl.exe"));
            cmd.args(["-d", distro, "--cd", path, "--exec", program]).args(args);
            journal::output(op_of(program, args), &mut cmd)?
        }
    };
    finish(out, &what)
}

/// Like `run`, with extra environment variables for the program.
pub fn run_env(loc: &Location, program: &str, args: &[&str], env: &[(&str, &str)]) -> Result<String> {
    let what = format!("{program} {}", args.join(" "));
    let out = match loc {
        Location::Windows { path } | Location::Local { path } => {
            let mut cmd = hidden(Command::new(program));
            cmd.args(args).current_dir(path).envs(env.iter().copied());
            journal::output(op_of(program, args), &mut cmd)?
        }
        Location::Wsl { distro, path } => {
            // `env` sets them inside the distro.
            let mut cmd = hidden(Command::new("wsl.exe"));
            cmd.args(["-d", distro, "--cd", path, "--exec", "env"]);
            cmd.args(env.iter().map(|(k, v)| format!("{k}={v}")));
            cmd.arg(program).args(args);
            journal::output(op_of(program, args), &mut cmd)?
        }
    };
    finish(out, &what)
}

/// Like `run_env`, for a program that may get stuck: stopped, with an error, after `limit`.
pub fn run_limited(loc: &Location, program: &str, args: &[&str], env: &[(&str, &str)], limit: std::time::Duration) -> Result<String> {
    use std::io::Read;
    use std::process::Stdio;
    let mut cmd = match loc {
        Location::Windows { path } | Location::Local { path } => {
            let mut cmd = hidden(Command::new(program));
            cmd.args(args).current_dir(path).envs(env.iter().copied());
            cmd
        }
        Location::Wsl { distro, path } => {
            let mut cmd = hidden(Command::new("wsl.exe"));
            cmd.args(["-d", distro, "--cd", path, "--exec", "env"]);
            cmd.args(env.iter().map(|(k, v)| format!("{k}={v}")));
            cmd.arg(program).args(args);
            cmd
        }
    };
    let (mut child, entry) = journal::spawn(op_of(program, args), cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()))?;
    // Read aside: a process left behind may keep the pipes open after the program is stopped.
    let (tx, rx) = std::sync::mpsc::channel();
    let (mut stdout, mut stderr) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    std::thread::spawn(move || {
        let errors = std::thread::spawn(move || {
            let mut text = Vec::new();
            let _ = stderr.read_to_end(&mut text);
            text
        });
        let mut out = Vec::new();
        let _ = stdout.read_to_end(&mut out);
        let _ = tx.send((out, errors.join().unwrap_or_default()));
    });
    let Ok((stdout, stderr)) = rx.recv_timeout(limit) else {
        // A .cmd runs its program as a child of its own: the whole family goes.
        journal::killing("no answer in time", Some(child.id()));
        #[cfg(windows)]
        let _ = journal::output("stop a program", hidden(Command::new("taskkill.exe")).args(["/T", "/F", "/PID", &child.id().to_string()]));
        let _ = child.kill();
        entry.ended(child.wait().ok().and_then(|s| s.code()));
        return Err(anyhow!("{program} did not answer in time"));
    };
    let status = child.wait()?;
    entry.ended(status.code());
    finish(Output { status, stdout, stderr }, program)
}

/// Runs a small `sh -c` script on a POSIX side (a WSL distro, or this Linux machine).
/// Extra values arrive as "$1", "$2"... `op`: what it is for, as the log of processes names it.
pub fn sh(op: &'static str, loc: &Location, script: &str, args: &[&str]) -> Result<String> {
    match loc {
        Location::Wsl { distro, .. } => wsl_sh(op, distro, script, args),
        Location::Local { .. } => {
            let mut cmd = Command::new("sh");
            cmd.args(["-c", script, "raya"]).args(args);
            finish(journal::output(op, &mut cmd)?, "sh")
        }
        Location::Windows { .. } => Err(anyhow!("sh scripts do not run on Windows projects")),
    }
}

/// Runs a small `sh -c` script inside a WSL distro. Extra values arrive as "$1", "$2"...
/// `op`: what it is for, as the log of processes names it.
pub fn wsl_sh(op: &'static str, distro: &str, script: &str, args: &[&str]) -> Result<String> {
    let mut cmd = hidden(Command::new("wsl.exe"));
    cmd.args(["-d", distro, "--exec", "sh", "-c", script, "raya"]).args(args);
    finish(journal::output(op, &mut cmd)?, "wsl sh")
}

/// `wsl.exe` prints its own messages in UTF-16LE; Linux programs print UTF-8.
pub fn decode_wsl_text(bytes: &[u8]) -> String {
    let looks_utf16 = bytes.len() >= 2 && bytes.iter().skip(1).step_by(2).take(16).all(|b| *b == 0);
    if looks_utf16 {
        let units: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(bytes).to_string()
    }
}

/// Installed WSL distros, default first.
pub fn wsl_distros() -> Vec<String> {
    let Ok(out) = journal::output("list distros", hidden(Command::new("wsl.exe")).args(["-l", "-q"])) else {
        return vec![];
    };
    // Without WSL (or without any distro) it prints an explanation instead of names.
    if !out.status.success() {
        return vec![];
    }
    decode_wsl_text(&out.stdout)
        .lines()
        .map(|l| l.trim().trim_matches('\u{feff}').to_string())
        .filter(|l| !l.is_empty() && !l.starts_with("docker-desktop"))
        .collect()
}

/// The user's home inside a WSL distro. Asked once per distro and kept for the rest of the
/// run (the plan usage alone used to ask every 30 s): each `wsl.exe` costs a process, and on
/// company machines a security agent may stop programs that start many of them.
pub fn wsl_home(distro: &str) -> Result<String> {
    static HOMES: OncePerDistro = OncePerDistro::new();
    HOMES.get(distro, || {
        let home = wsl_sh("home folder", distro, "printf %s \"$HOME\"", &[])?;
        if home.starts_with('/') { Ok(home) } else { Err(anyhow!("no home folder in {distro}")) }
    })
}

/// Something about a WSL distro that stays the same while Raya runs. Asked once: whoever asks
/// while the first answer is on its way waits for it. A failure is not kept.
pub(crate) struct OncePerDistro(Mutex<BTreeMap<String, Arc<Mutex<Option<String>>>>>);

impl OncePerDistro {
    pub(crate) const fn new() -> Self {
        Self(Mutex::new(BTreeMap::new()))
    }

    pub(crate) fn get(&self, distro: &str, ask: impl FnOnce() -> Result<String>) -> Result<String> {
        // Each distro has its own lock: one that is slow to start does not hold the others.
        let one = self.0.lock().unwrap_or_else(|e| e.into_inner()).entry(distro.to_string()).or_default().clone();
        let mut known = one.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(value) = known.as_ref() {
            return Ok(value.clone());
        }
        let value = ask()?;
        *known = Some(value.clone());
        Ok(value)
    }
}

/// Puts Raya's scripts (name, text) in `~/.raya/bin` of a WSL distro, runnable. The files are
/// read back through Windows; a `wsl.exe` runs only when one is new or different, and once per
/// distro in each run of Raya (a file may have lost its permission).
pub(crate) fn wsl_scripts(distro: &str, inside: &str, host: &str, scripts: &[(&str, &str)]) -> Result<()> {
    static READY: Mutex<BTreeSet<(String, String)>> = Mutex::new(BTreeSet::new());
    let ready = || READY.lock().unwrap_or_else(|e| e.into_inner());
    let mut paths = Vec::new();
    for (name, text) in scripts {
        let file = host_path(host, &format!("bin/{name}"));
        let same = std::fs::read(&file).is_ok_and(|now| now == text.as_bytes());
        if !same {
            std::fs::write(&file, text)?;
        }
        if !same || !ready().contains(&(distro.to_string(), name.to_string())) {
            paths.push(format!("{inside}/bin/{name}"));
        }
    }
    if paths.is_empty() {
        return Ok(());
    }
    wsl_sh("make scripts runnable", distro, r#"chmod +x "$@""#, &paths.iter().map(String::as_str).collect::<Vec<_>>())?;
    ready().extend(scripts.iter().map(|(name, _)| (distro.to_string(), name.to_string())));
    Ok(())
}

/// The user's own login shell in a WSL distro when it reads POSIX scripts (bash, zsh, sh,
/// dash, ksh, ash), so PATH set up in its rc files (nvm, ~/.opencode/bin...) is there; else
/// bash. The shell is tried once first: one whose rc files hang or take over the terminal
/// (starting tmux, asking something) would break every agent, so bash is used instead.
/// Asked once per distro; only a clear answer is kept for the rest of the run.
pub fn wsl_shell(distro: &str) -> String {
    use std::collections::HashMap;
    use std::sync::{Mutex, OnceLock};
    // A fallback to bash because the shell did not answer in time is kept only for a while
    // (a cold WSL start is slow once; rc files that hang are slow every time).
    static CACHE: OnceLock<Mutex<HashMap<String, (String, Option<std::time::Instant>)>>> = OnceLock::new();
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    if let Some((s, until)) = cache.lock().unwrap().get(distro) {
        if until.is_none_or(|u| std::time::Instant::now() < u) {
            return s.clone();
        }
    }
    let Ok(found) = wsl_sh("login shell", distro, "getent passwd \"$(id -un)\" | cut -d: -f7", &[]) else {
        return "bash".into(); // could not ask (WSL starting up?): try again next time
    };
    let found = found.trim().to_string();
    let name = found.rsplit('/').next().unwrap_or("");
    let posix = found.starts_with('/') && matches!(name, "bash" | "zsh" | "sh" | "dash" | "ksh" | "ash");
    let timed_out = posix && name != "bash" && !wsl_shell_answers(distro, &found);
    let shell = if posix && !timed_out { found } else { "bash".to_string() };
    let until = timed_out.then(|| std::time::Instant::now() + std::time::Duration::from_secs(600));
    cache.lock().unwrap().insert(distro.to_string(), (shell.clone(), until));
    shell
}

/// True when `<shell> -lic` runs a command and returns within a few seconds.
fn wsl_shell_answers(distro: &str, shell: &str) -> bool {
    let mut cmd = hidden(Command::new("wsl.exe"));
    cmd.args(["-d", distro, "--exec", shell, "-lic", "printf raya-ok"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null());
    let Ok((mut child, entry)) = journal::spawn("login shell check", &mut cmd) else { return false };
    let started = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                entry.ended(status.code());
                break;
            }
            Ok(None) if started.elapsed() > std::time::Duration::from_secs(6) => {
                journal::killing("no answer in time", Some(child.id()));
                let _ = child.kill();
                entry.ended(child.wait().ok().and_then(|s| s.code()));
                return false;
            }
            Ok(None) => std::thread::sleep(std::time::Duration::from_millis(60)),
            Err(_) => return false,
        }
    }
    let mut out = String::new();
    if let Some(mut o) = child.stdout.take() {
        use std::io::Read;
        let _ = o.read_to_string(&mut out);
    }
    out.contains("raya-ok")
}

/// The Windows view of a Linux path: `\\wsl.localhost\<distro>\home\...`.
pub fn wsl_unc(distro: &str, linux_path: &str) -> String {
    format!(r"\\wsl.localhost\{}{}", distro, linux_path.replace('/', "\\"))
}

/// Turns a folder the user picked into a Location. `\\wsl.localhost\Distro\...` and
/// `\\wsl$\Distro\...` become WSL locations; anything else is a folder on this machine.
pub fn location_from_picked(path: &str) -> Location {
    if !cfg!(windows) {
        let p = path.trim_end_matches('/');
        return Location::Local { path: if p.is_empty() { "/".into() } else { p.to_string() } };
    }
    let p = path.trim_end_matches(['\\', '/']);
    let lower = p.to_ascii_lowercase();
    for prefix in [r"\\wsl.localhost\", r"\\wsl$\"] {
        if lower.starts_with(prefix) {
            let rest = &p[prefix.len()..];
            let (distro, tail) = rest.split_once('\\').unwrap_or((rest, ""));
            let linux = format!("/{}", tail.replace('\\', "/"));
            return Location::Wsl { distro: distro.to_string(), path: linux };
        }
    }
    Location::Windows { path: p.to_string() }
}

pub fn user_home_windows() -> String {
    std::env::var("USERPROFILE").unwrap_or_else(|_| r"C:\Users\Public".into())
}

/// The user's home folder on a Linux (or other Unix) machine.
pub fn local_home() -> String {
    std::env::var("HOME").ok().filter(|h| !h.is_empty()).unwrap_or_else(|| "/tmp".into())
}

/// A path on the machine Raya runs on: `base` plus `rel` (written with `/`), using this
/// system's separator. Windows paths, and `\\wsl.localhost\...` paths, get `\`.
pub fn host_path(base: &str, rel: &str) -> String {
    let sep = std::path::MAIN_SEPARATOR;
    let rel = rel.trim_start_matches('/').replace('/', &sep.to_string());
    format!("{}{sep}{rel}", base.trim_end_matches(sep))
}

/// The shell that runs a Local task's terminal. The user's own shell when it reads POSIX
/// scripts (bash, zsh, sh, dash), so PATH set up in its rc files (nvm, ~/.local/bin) is there;
/// otherwise (fish, nushell...) bash.
pub fn local_shell() -> String {
    let shell = std::env::var("SHELL").unwrap_or_default();
    let name = shell.rsplit('/').next().unwrap_or("");
    if matches!(name, "bash" | "zsh" | "sh" | "dash" | "ksh") && std::path::Path::new(&shell).exists() {
        shell
    } else {
        "bash".into()
    }
}

/// Finds a program on the Windows PATH.
/// PATH as Windows has it now: the app's own PATH plus the folders added since the app started
/// (by an agent installer that just ran, say), read from the registry. Elsewhere: the app's PATH.
pub fn windows_path() -> String {
    let current = std::env::var("PATH").unwrap_or_default();
    #[cfg(not(windows))]
    {
        current
    }
    #[cfg(windows)]
    {
        let mut parts: Vec<String> = current.split(';').filter(|p| !p.is_empty()).map(String::from).collect();
        for user in [true, false] {
            let Some(value) = env_from_registry(user, "Path") else { continue };
            for dir in value.split(';').map(expand_env_vars) {
                let dir = dir.trim().to_string();
                if !dir.is_empty() && !parts.iter().any(|p| p.trim_end_matches('\\').eq_ignore_ascii_case(dir.trim_end_matches('\\'))) {
                    parts.push(dir);
                }
            }
        }
        parts.join(";")
    }
}

/// A variable of the user's environment on this machine, non-empty: Raya's own, else (on
/// Windows) the one set since Raya started, as the registry has it now.
pub fn user_env(name: &str) -> Option<String> {
    if let Some(v) = std::env::var(name).ok().filter(|v| !v.trim().is_empty()) {
        return Some(v);
    }
    #[cfg(windows)]
    for user in [true, false] {
        if let Some(v) = env_from_registry(user, name).map(|v| expand_env_vars(&v)).filter(|v| !v.trim().is_empty()) {
            return Some(v);
        }
    }
    None
}

/// A variable of the user's (or the machine's) environment as the registry has it now, unexpanded.
#[cfg(windows)]
fn env_from_registry(user: bool, name: &str) -> Option<String> {
    use windows_sys::Win32::System::Registry::{
        RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_NOEXPAND, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ,
    };
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (root, key) = if user {
        (HKEY_CURRENT_USER, wide("Environment"))
    } else {
        (HKEY_LOCAL_MACHINE, wide(r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment"))
    };
    let name = wide(name);
    let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND;
    let mut size: u32 = 0;
    // SAFETY: both strings end in a NUL, and the buffer is as large as `size` says.
    unsafe {
        if RegGetValueW(root, key.as_ptr(), name.as_ptr(), flags, std::ptr::null_mut(), std::ptr::null_mut(), &mut size) != 0 {
            return None;
        }
        let mut buf = vec![0u16; size as usize / 2 + 1];
        let mut size = (buf.len() * 2) as u32;
        if RegGetValueW(root, key.as_ptr(), name.as_ptr(), flags, std::ptr::null_mut(), buf.as_mut_ptr().cast(), &mut size) != 0 {
            return None;
        }
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..len]))
    }
}

/// `%USERPROFILE%\.local\bin` → `C:\Users\me\.local\bin`. A variable made after Raya started
/// (an installer's `%NVM_HOME%`, say) is read from the registry.
#[cfg(windows)]
fn expand_env_vars(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(start) = rest.find('%') {
        let Some(len) = rest[start + 1..].find('%') else { break };
        let name = &rest[start + 1..start + 1 + len];
        out.push_str(&rest[..start]);
        let value = if name.is_empty() {
            None
        } else {
            std::env::var(name)
                .ok()
                .or_else(|| env_from_registry(true, name).map(|v| v.replace(&format!("%{name}%"), "")))
                .or_else(|| env_from_registry(false, name).map(|v| v.replace(&format!("%{name}%"), "")))
        };
        match value {
            Some(v) => out.push_str(&v),
            None => out.push_str(&rest[start..start + len + 2]),
        }
        rest = &rest[start + len + 2..];
    }
    out.push_str(rest);
    out
}

pub fn which_windows(program: &str) -> Option<String> {
    let path = windows_path();
    // Never the bare name: next to `code.cmd` VS Code ships `code`, a shell script Windows
    // cannot start ("not a valid Win32 application"; npm does the same for its commands).
    let exts = [".exe", ".cmd", ".bat"];
    for dir in std::env::split_paths(&path) {
        for ext in exts {
            let candidate = dir.join(format!("{program}{ext}"));
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().to_string());
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn path_follows_the_registry() {
        let home = std::env::var("USERPROFILE").unwrap();
        assert_eq!(expand_env_vars(r"%USERPROFILE%\.local\bin"), format!(r"{home}\.local\bin"));
        assert_eq!(expand_env_vars("50% off"), "50% off");
        let fresh = windows_path();
        for dir in std::env::var("PATH").unwrap().split(';').filter(|d| !d.is_empty()) {
            assert!(fresh.split(';').any(|d| d == dir), "{dir}");
        }
        // The machine's PATH is always in the registry, read as Unicode.
        assert!(env_from_registry(false, "Path").is_some_and(|v| v.to_lowercase().contains("system32")));
    }

    #[test]
    fn stops_what_does_not_answer() {
        let path = local_home();
        let started = std::time::Instant::now();
        let second = std::time::Duration::from_secs(1);
        let (loc, stuck, quick) = if cfg!(windows) {
            (Location::Windows { path: user_home_windows() }, ("cmd.exe", vec!["/c", "ping -n 30 127.0.0.1"]), ("cmd.exe", vec!["/c", "echo ok"]))
        } else {
            (Location::Local { path }, ("sleep", vec!["30"]), ("echo", vec!["ok"]))
        };
        assert!(run_limited(&loc, stuck.0, &stuck.1, &[], second).is_err());
        assert!(started.elapsed() < second * 15);
        assert_eq!(run_limited(&loc, quick.0, &quick.1, &[], second * 20).unwrap(), "ok");
    }

    #[test]
    #[cfg(windows)]
    fn only_finds_what_windows_can_start() {
        if let Some(code) = which_windows("code") {
            assert!([".exe", ".cmd", ".bat"].iter().any(|e| code.to_lowercase().ends_with(e)), "{code}");
        }
        assert!(which_windows("explorer").is_some());
    }

    #[test]
    #[cfg(windows)]
    fn picks_wsl_paths() {
        assert_eq!(
            location_from_picked(r"\\wsl.localhost\Ubuntu-22.04\home\m\app\"),
            Location::Wsl { distro: "Ubuntu-22.04".into(), path: "/home/m/app".into() }
        );
        assert_eq!(
            location_from_picked(r"\\wsl$\Ubuntu\srv"),
            Location::Wsl { distro: "Ubuntu".into(), path: "/srv".into() }
        );
        assert_eq!(location_from_picked(r"C:\code\app"), Location::Windows { path: r"C:\code\app".into() });
    }

    #[test]
    #[cfg(not(windows))]
    fn picks_local_paths() {
        assert_eq!(location_from_picked("/home/m/app/"), Location::Local { path: "/home/m/app".into() });
        assert_eq!(host_path("/home/m/.raya", "bus/turns"), "/home/m/.raya/bus/turns");
    }

    #[test]
    #[cfg(windows)]
    fn joins_host_paths() {
        assert_eq!(host_path(r"C:\Users\m\.raya", "bus/turns"), r"C:\Users\m\.raya\bus\turns");
    }

    #[test]
    fn asked_once_per_distro_and_failures_again() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let known = OncePerDistro::new();
        let asked = AtomicUsize::new(0);
        assert!(known.get("Ubuntu", || Err(anyhow!("WSL is starting"))).is_err());
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    let home = known.get("Ubuntu", || {
                        asked.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(std::time::Duration::from_millis(50));
                        Ok("/home/m".into())
                    });
                    assert_eq!(home.unwrap(), "/home/m");
                });
            }
        });
        assert_eq!(asked.load(Ordering::SeqCst), 1);
        assert_eq!(known.get("Debian", || Ok("/root".into())).unwrap(), "/root");
    }

    #[test]
    fn the_log_never_gets_arguments() {
        assert_eq!(op_of("git", &["-c", "core.quotepath=off", "diff", "--numstat", "abc"]), "git diff");
        assert_eq!(op_of("git", &["commit", "-m", "a secret"]), "git commit");
        assert_eq!(op_of("git", &["what-is-this", "token"]), "git");
        assert_eq!(op_of("something", &["token"]), "other");
    }

    #[test]
    fn decodes_utf16() {
        let bytes: Vec<u8> = "Ubuntu\r\n".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        assert_eq!(decode_wsl_text(&bytes), "Ubuntu\r\n");
    }
}
