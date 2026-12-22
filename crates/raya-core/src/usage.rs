//! Claude Code's plan usage: how much of the 5-hour session limit and of the weekly limit is
//! used, as Claude Code itself reports it to its status line (`rate_limits`, Claude Code
//! 2.1.80 and later, Pro/Max plans).
//!
//! Raya gives each Claude task a status line command (in the task's `--settings` file) that
//! keeps the last report in `~/.raya/usage/claude.json` and then runs the user's own status
//! line, if they have one, with the same input. Nothing is read from the network and no
//! sign-in token is touched; the app only reads that small file, now and then, while its
//! window is visible. WSL and Linux only for now: on Windows it would start PowerShell on every
//! status line refresh.

use crate::exec::{self, host_path};
use crate::model::Location;
use crate::tasks::{raya_dir, user_settings_home};
use anyhow::Result;
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(true);

/// The user's setting ("Claude usage in the status bar"). Off: tasks get no status line.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// The status line script. `$1` is Raya's folder on that side.
pub const STATUSLINE_SH: &str = r#"#!/bin/sh
# raya-statusline: the Claude Code status line Raya sets for its tasks. It keeps the plan usage
# Claude Code reports (5-hour session and week) for Raya's status bar, then shows the user's
# own status line, if they have one, with the same input.
r="$1"
t="$r/usage/.in.$$"
mkdir -p "$r/usage" && cat > "$t" || exit 0
if grep -q '"rate_limits"' "$t"; then
  cp "$t" "$r/usage/claude.json.tmp" && mv "$r/usage/claude.json.tmp" "$r/usage/claude.json"
fi
[ -s "$r/statusline-user" ] && sh "$r/statusline-user" < "$t"
rm -f "$t"
exit 0
"#;

/// Puts the script in place and returns the `statusLine` entry for a task's Claude settings,
/// keeping the user's own status line (from `~/.claude/settings.json`) running through it.
/// None: off, or a side where it is not offered (Windows).
pub fn statusline(loc: &Location) -> Result<Option<serde_json::Value>> {
    if !enabled() || matches!(loc, Location::Windows { .. }) {
        return Ok(None);
    }
    let (inside, host) = raya_dir(loc)?;
    std::fs::create_dir_all(host_path(&host, "bin"))?;
    std::fs::create_dir_all(host_path(&host, "usage"))?;
    std::fs::write(host_path(&host, "bin/raya-statusline"), STATUSLINE_SH)?;
    match loc {
        Location::Wsl { distro, .. } => {
            exec::wsl_sh("make scripts runnable", distro, r#"chmod +x "$1/bin/raya-statusline""#, &[&inside])?;
        }
        _ => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(host_path(&host, "bin/raya-statusline"), std::fs::Permissions::from_mode(0o755))?;
            }
        }
    }
    // The user's own status line keeps showing (Raya's --settings would otherwise replace it).
    let mut padding = None;
    let user_cmd = user_settings_home(loc)
        .ok()
        .and_then(|home| std::fs::read_to_string(host_path(&home, ".claude/settings.json")).ok())
        .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
        .and_then(|v| {
            let sl = v.get("statusLine")?;
            padding = sl.get("padding").cloned();
            sl.get("command")?.as_str().map(String::from)
        })
        .filter(|c| !c.contains("raya-statusline"));
    let user_file = host_path(&host, "statusline-user");
    match user_cmd {
        Some(c) => std::fs::write(&user_file, format!("{c}\n"))?,
        None => {
            let _ = std::fs::remove_file(&user_file);
        }
    }
    let mut entry = serde_json::json!({
        "type": "command",
        "command": format!("sh '{inside}/bin/raya-statusline' '{inside}'"),
    });
    if let Some(p) = padding {
        entry["padding"] = p;
    }
    Ok(Some(entry))
}

/// One limit window: percent used (0-100) and when it starts over (seconds since 1970).
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Window {
    pub used: f64,
    pub resets_at: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ClaudeUsage {
    /// The 5-hour session limit.
    pub session: Option<Window>,
    /// The weekly limit.
    pub week: Option<Window>,
    /// When Claude Code last reported it (seconds since 1970).
    pub updated: u64,
}

/// Reads a status line report. A window that has already started over is left out (its
/// percent no longer means anything); with neither window left, None.
pub fn parse(text: &str, updated: u64, now: u64) -> Option<ClaudeUsage> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let limits = v.get("rate_limits")?;
    let window = |key: &str| -> Option<Window> {
        let w = limits.get(key)?;
        let used = w.get("used_percentage")?.as_f64()?.clamp(0.0, 100.0);
        let resets_at = w.get("resets_at").and_then(|r| r.as_u64().or_else(|| r.as_f64().map(|f| f as u64)))?;
        (resets_at > now).then_some(Window { used, resets_at })
    };
    let (session, week) = (window("five_hour"), window("seven_day"));
    (session.is_some() || week.is_some()).then_some(ClaudeUsage { session, week, updated })
}

/// The latest report among the given sides (one location per WSL distro or Linux).
pub fn read(locs: &[Location]) -> Option<ClaudeUsage> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    let mut best: Option<(u64, String)> = None;
    for loc in locs {
        if matches!(loc, Location::Windows { .. }) {
            continue;
        }
        let Ok((_, host)) = raya_dir(loc) else { continue };
        let file = host_path(&host, "usage/claude.json");
        let Ok(meta) = std::fs::metadata(&file) else { continue };
        let mtime = meta
            .modified()
            .ok()
            .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if best.as_ref().is_some_and(|(t, _)| *t >= mtime) {
            continue;
        }
        if let Ok(text) = std::fs::read_to_string(&file) {
            best = Some((mtime, text));
        }
    }
    let (mtime, text) = best?;
    parse(&text, mtime, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_status_line_report() {
        let text = r#"{"model":{"id":"x"},"rate_limits":{"five_hour":{"used_percentage":23.5,"resets_at":2000},"seven_day":{"used_percentage":41.2,"resets_at":9000}}}"#;
        let u = parse(text, 5, 1000).unwrap();
        assert_eq!(u.session, Some(Window { used: 23.5, resets_at: 2000 }));
        assert_eq!(u.week, Some(Window { used: 41.2, resets_at: 9000 }));
        // The session started over: only the week is left.
        let later = parse(text, 5, 3000).unwrap();
        assert_eq!((later.session, later.week.map(|w| w.used)), (None, Some(41.2)));
        // Both over, no limits at all, or not JSON: nothing to show.
        assert_eq!(parse(text, 5, 10_000), None);
        assert_eq!(parse(r#"{"model":{}}"#, 5, 0), None);
        assert_eq!(parse("not json", 5, 0), None);
    }

    #[test]
    #[cfg(unix)]
    fn the_script_keeps_the_report_and_runs_the_users_line() {
        let dir = std::env::temp_dir().join(format!("raya-statusline-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let r = dir.to_string_lossy().to_string();
        std::fs::write(dir.join("statusline-user"), "printf 'mine:'; cat\n").unwrap();
        let script = dir.join("s.sh");
        std::fs::write(&script, STATUSLINE_SH).unwrap();
        let run = |input: &str| {
            use std::io::Write;
            let mut c = std::process::Command::new("sh")
                .arg(&script)
                .arg(&r)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            c.stdin.take().unwrap().write_all(input.as_bytes()).unwrap();
            String::from_utf8(c.wait_with_output().unwrap().stdout).unwrap()
        };
        // No limits yet: nothing kept, the user's line still shows.
        assert_eq!(run(r#"{"a":1}"#), r#"mine:{"a":1}"#);
        assert!(!dir.join("usage/claude.json").exists());
        let report = r#"{"rate_limits":{"five_hour":{"used_percentage":7,"resets_at":1}}}"#;
        assert_eq!(run(report), format!("mine:{report}"));
        assert_eq!(std::fs::read_to_string(dir.join("usage/claude.json")).unwrap(), report);
        // Without a line of their own, it prints nothing.
        std::fs::remove_file(dir.join("statusline-user")).unwrap();
        assert_eq!(run(report), "");
        let left: Vec<_> = std::fs::read_dir(dir.join("usage")).unwrap().map(|e| e.unwrap().file_name()).collect();
        assert_eq!(left.len(), 1, "{left:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
