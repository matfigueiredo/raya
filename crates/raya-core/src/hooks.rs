//! Small status hooks in the user's own Gemini CLI and OpenCode setup, so their task cards
//! move like Claude Code's. They write to `$RAYA_STATUS_FILE`, which only Raya's terminals
//! set: anywhere else they do nothing. Installed when a task of that agent starts; removable
//! with `remove`.

use crate::exec::{host_path, local_home, user_home_windows, wsl_home, wsl_unc};
use crate::model::Location;
use anyhow::{anyhow, Result};
use serde_json::{json, Map, Value};

/// Every command Raya puts in someone else's config carries this, so it can be found again.
const MARK: &str = "RAYA_STATUS_FILE";
const OPENCODE_PLUGIN: &str = "raya-status.js";

/// The user's home on the project's side, as the app can open it.
fn home(loc: &Location) -> Result<String> {
    Ok(match loc {
        Location::Windows { .. } => user_home_windows(),
        Location::Local { .. } => local_home(),
        Location::Wsl { distro, .. } => wsl_unc(distro, &wsl_home(distro)?),
    })
}

/// The command Gemini runs for one state. Gemini runs hooks with `bash -c` on Linux and
/// PowerShell on Windows. Prints nothing (Gemini reads a hook's stdout as JSON).
fn gemini_command(windows: bool, state: &str) -> String {
    if windows {
        format!("if ($env:{MARK}) {{ Set-Content -NoNewline -LiteralPath $env:{MARK} -Value {state} }}")
    } else {
        format!("[ -n \"${MARK}\" ] && printf {state} > \"${MARK}\"; exit 0")
    }
}

fn is_ours(hook: &Value) -> bool {
    hook.get("command").and_then(Value::as_str).is_some_and(|c| c.contains(MARK))
}

/// Takes Raya's hooks out of a Gemini `hooks` object; drops groups and events left empty.
fn strip(hooks: &mut Map<String, Value>) {
    // Only what held Raya's hooks is dropped when empty; the user's own empty entries stay.
    let mut emptied_events = Vec::new();
    for (event, groups) in hooks.iter_mut() {
        let Some(list) = groups.as_array_mut() else { continue };
        let before = list.len();
        list.retain_mut(|g| {
            let Some(inner) = g.get_mut("hooks").and_then(Value::as_array_mut) else { return true };
            let had = inner.len();
            inner.retain(|h| !is_ours(h));
            !(inner.is_empty() && had > 0)
        });
        if list.is_empty() && before > 0 {
            emptied_events.push(event.clone());
        }
    }
    for e in emptied_events {
        hooks.remove(&e);
    }
}

/// Gemini's `settings.json` with Raya's hooks in it. `existing`: the file's text (None: no
/// file yet). Ok(None): nothing to change. Err: the file is not plain JSON, leave it alone.
pub fn gemini_merged(existing: Option<&str>, windows: bool) -> Result<Option<String>> {
    let mut root: Value = match existing.map(str::trim).filter(|t| !t.is_empty()) {
        Some(text) => serde_json::from_str(text.trim_start_matches('\u{feff}'))?,
        None => json!({}),
    };
    let before = root.clone();
    let obj = root.as_object_mut().ok_or_else(|| anyhow!("settings.json is not an object"))?;
    let hooks = obj.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks.as_object_mut().ok_or_else(|| anyhow!("hooks is not an object"))?;
    strip(hooks);
    for (event, state) in [("BeforeAgent", "working"), ("AfterAgent", "done"), ("Notification", "waiting")] {
        let group = json!({
            "hooks": [{ "type": "command", "name": "raya-status", "command": gemini_command(windows, state), "timeout": 5000 }]
        });
        let list = hooks.entry(event).or_insert_with(|| json!([]));
        let list = list.as_array_mut().ok_or_else(|| anyhow!("hooks.{event} is not a list"))?;
        list.push(group);
    }
    if root == before {
        return Ok(None);
    }
    Ok(Some(serde_json::to_string_pretty(&root)? + "\n"))
}

/// Gemini's `settings.json` without Raya's hooks. Ok(None): nothing of Raya's in it.
pub fn gemini_unmerged(existing: &str) -> Result<Option<String>> {
    let mut root: Value = serde_json::from_str(existing.trim().trim_start_matches('\u{feff}'))?;
    let before = root.clone();
    if let Some(obj) = root.as_object_mut() {
        if let Some(hooks) = obj.get_mut("hooks").and_then(Value::as_object_mut) {
            let had = hooks.len();
            strip(hooks);
            if hooks.is_empty() && had > 0 {
                obj.remove("hooks");
            }
        }
    }
    if root == before {
        return Ok(None);
    }
    Ok(Some(serde_json::to_string_pretty(&root)? + "\n"))
}

fn write_atomic(path: &str, text: &str) -> Result<()> {
    if let Some(dir) = std::path::Path::new(path).parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = format!("{path}.raya-tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

fn gemini_settings(loc: &Location) -> Result<String> {
    Ok(host_path(&home(loc)?, ".gemini/settings.json"))
}

/// Puts the hooks in this side's `~/.gemini/settings.json` (once; later calls change nothing).
pub fn install_gemini(loc: &Location) -> Result<()> {
    let path = gemini_settings(loc)?;
    let existing = match std::fs::read_to_string(&path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    if let Some(text) = gemini_merged(existing.as_deref(), matches!(loc, Location::Windows { .. }))? {
        write_atomic(&path, &text)?;
    }
    Ok(())
}

/// OpenCode loads every `.js` in `~/.config/opencode/plugins/`. This one only acts inside a
/// Raya terminal, and never lets an error reach OpenCode.
pub const OPENCODE_PLUGIN_JS: &str = r#"// Written by Raya (https://useraya.io): tells Raya when OpenCode is working, waiting for
// you or done, so its task card moves. Does nothing outside a Raya terminal. Raya removes
// it from its settings; deleting this file is fine too.
import { writeFileSync } from "node:fs";

export const RayaStatus = async () => {
  const file = process.env.RAYA_STATUS_FILE;
  if (!file) return {};
  const busy = new Set();
  const put = (s) => {
    try {
      writeFileSync(file, s);
    } catch {}
  };
  return {
    event: async ({ event }) => {
      try {
        const type = event && event.type;
        const p = (event && event.properties) || {};
        if (type === "session.status") {
          const s = p.status && p.status.type;
          if (s === "busy" || s === "retry") {
            busy.add(p.sessionID);
            put("working");
          } else if (s === "idle") {
            busy.delete(p.sessionID);
            if (busy.size === 0) put("done");
          }
        } else if (type === "session.idle") {
          busy.delete(p.sessionID);
          if (busy.size === 0) put("done");
        } else if (type === "permission.asked" || type === "permission.updated" || type === "question.asked") {
          put("waiting");
        } else if (type === "permission.replied" || type === "question.replied") {
          put("working");
        }
      } catch {}
    },
  };
};
"#;

fn opencode_plugin(loc: &Location) -> Result<String> {
    Ok(host_path(&home(loc)?, &format!(".config/opencode/plugins/{OPENCODE_PLUGIN}")))
}

/// Writes Raya's OpenCode plugin (only when missing or different).
pub fn install_opencode(loc: &Location) -> Result<()> {
    let path = opencode_plugin(loc)?;
    if std::fs::read_to_string(&path).ok().as_deref() == Some(OPENCODE_PLUGIN_JS) {
        return Ok(());
    }
    write_atomic(&path, OPENCODE_PLUGIN_JS)
}

/// Takes Raya's hooks out of Gemini's settings and deletes the OpenCode plugin on one side.
pub fn remove(loc: &Location) -> Result<()> {
    let mut errors = Vec::new();
    match gemini_settings(loc) {
        Ok(path) => {
            if let Ok(text) = std::fs::read_to_string(&path) {
                match gemini_unmerged(&text) {
                    Ok(Some(clean)) => {
                        if let Err(e) = write_atomic(&path, &clean) {
                            errors.push(format!("{path}: {e}"));
                        }
                    }
                    Ok(None) => {}
                    Err(e) => errors.push(format!("{path}: {e}")),
                }
            }
        }
        Err(e) => errors.push(e.to_string()),
    }
    if let Ok(path) = opencode_plugin(loc) {
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => errors.push(format!("{path}: {e}")),
        }
    }
    if errors.is_empty() {
        Ok(())
    } else {
        Err(anyhow!("{}", errors.join("; ")))
    }
}

/// Every side Raya may have put hooks on: this machine, plus the WSL distros in use.
pub fn known_locations(distros: &[String]) -> Vec<Location> {
    let mut out = vec![if cfg!(windows) { Location::Windows { path: String::new() } } else { Location::Local { path: String::new() } }];
    out.extend(distros.iter().map(|d| Location::Wsl { distro: d.clone(), path: String::new() }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gemini_merge_keeps_the_users_settings() {
        let mine = r#"{
  "theme": "Dracula",
  "hooks": {
    "AfterAgent": [{ "hooks": [{ "type": "command", "command": "notify-send hi" }] }],
    "BeforeTool": [{ "matcher": "run_shell_command", "hooks": [{ "type": "command", "command": "./check.sh" }] }]
  }
}"#;
        for windows in [false, true] {
            let merged = gemini_merged(Some(mine), windows).unwrap().unwrap();
            let v: Value = serde_json::from_str(&merged).unwrap();
            assert_eq!(v["theme"], "Dracula");
            assert_eq!(v["hooks"]["BeforeTool"][0]["hooks"][0]["command"], "./check.sh");
            let after = v["hooks"]["AfterAgent"].as_array().unwrap();
            assert_eq!(after.len(), 2);
            assert_eq!(after[0]["hooks"][0]["command"], "notify-send hi");
            assert!(after[1]["hooks"][0]["command"].as_str().unwrap().contains("done"));
            assert!(v["hooks"]["BeforeAgent"][0]["hooks"][0]["command"].as_str().unwrap().contains("working"));
            assert!(v["hooks"]["Notification"][0]["hooks"][0]["command"].as_str().unwrap().contains("waiting"));
            // Again: nothing to change.
            assert_eq!(gemini_merged(Some(&merged), windows).unwrap(), None);
            // Removed: back to what the user had.
            let clean = gemini_unmerged(&merged).unwrap().unwrap();
            assert_eq!(serde_json::from_str::<Value>(&clean).unwrap(), serde_json::from_str::<Value>(mine).unwrap());
            assert_eq!(gemini_unmerged(&clean).unwrap(), None);
        }
        // No file yet; and removal leaves no empty "hooks" behind.
        let fresh = gemini_merged(None, false).unwrap().unwrap();
        assert_eq!(gemini_unmerged(&fresh).unwrap().unwrap().trim(), "{}");
        let themed = gemini_merged(Some(r#"{"theme":"x"}"#), false).unwrap().unwrap();
        assert_eq!(serde_json::from_str::<Value>(&gemini_unmerged(&themed).unwrap().unwrap()).unwrap(), json!({"theme": "x"}));
        // A file with comments (or broken) is never touched.
        assert!(gemini_merged(Some("{ // mine\n \"a\": 1 }"), false).is_err());
        assert!(gemini_merged(Some("[1]"), false).is_err());
    }

    #[test]
    #[cfg(unix)]
    fn gemini_command_is_silent_and_harmless() {
        let dir = std::env::temp_dir().join(format!("raya-gemini-hook-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("status");
        let cmd = gemini_command(false, "done");
        // Outside Raya: no output, no file, success.
        let out = std::process::Command::new("bash").args(["-c", &cmd]).env_remove(MARK).output().unwrap();
        assert!(out.status.success() && out.stdout.is_empty());
        assert!(!file.exists());
        let out = std::process::Command::new("bash").args(["-c", &cmd]).env(MARK, &file).output().unwrap();
        assert!(out.status.success() && out.stdout.is_empty());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "done");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
