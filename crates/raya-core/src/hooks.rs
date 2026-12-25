//! Small status hooks in the user's own Antigravity, Gemini CLI, OpenCode and GitHub Copilot setup, so their task cards
//! move like Claude Code's. They write to `$RAYA_STATUS_FILE`, and only when `$RAYA_AGENT`
//! names them: Raya sets both in that agent's own terminal, so anywhere else (and for, say,
//! a `gemini -p` run inside another agent's task) they do nothing. Installed when a task of
//! that agent starts, unless the user turned them off in the settings; removable with `remove`.

use crate::exec::{host_path, local_home, user_env, user_home_windows, wsl_home, wsl_sh, wsl_unc, OncePerDistro};
use crate::model::Location;
use anyhow::{anyhow, Result};
use serde_json::{json, Map, Value};

/// Every command Raya puts in someone else's config carries this, so it can be found again.
const MARK: &str = "RAYA_STATUS_FILE";
const OPENCODE_PLUGIN: &str = "raya-status.js";
const COPILOT_HOOKS: &str = "raya-status.json";
/// Raya's entry among Antigravity's named hooks.
const AGY_KEY: &str = "raya-status";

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
        format!("if ($env:RAYA_AGENT -eq 'gemini' -and $env:{MARK}) {{ Set-Content -NoNewline -LiteralPath $env:{MARK} -Value {state} }}")
    } else {
        format!("[ \"$RAYA_AGENT\" = gemini ] && [ -n \"${MARK}\" ] && printf {state} > \"${MARK}\"; exit 0")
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
        Some(text) => {
            rewritable(text)?;
            serde_json::from_str(text.trim_start_matches('\u{feff}'))?
        }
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
    rewritable(existing)?;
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

/// A number too long to survive being read and written back (it would come out rounded):
/// such a file is left alone, like one that is not plain JSON.
fn rewritable(text: &str) -> Result<()> {
    let (mut in_string, mut escaped, mut digits) = (false, false, 0);
    for c in text.chars() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        if c == '"' {
            in_string = true;
        }
        digits = if c.is_ascii_digit() { digits + 1 } else { 0 };
        if digits > 15 {
            return Err(anyhow!("settings.json has a number Raya cannot rewrite exactly"));
        }
    }
    Ok(())
}

/// Replaces a file's content in one step. A symlink is followed (the file it points to is
/// the one rewritten), the file keeps its permissions, and a read-only file is left alone.
fn write_atomic(path: &str, text: &str) -> Result<()> {
    use std::sync::Mutex;
    static WRITING: Mutex<()> = Mutex::new(());
    let _one_at_a_time = WRITING.lock().unwrap_or_else(|e| e.into_inner());
    let path = std::path::Path::new(path);
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let target = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let perms = std::fs::metadata(&target).ok().map(|m| m.permissions());
    if perms.as_ref().is_some_and(|p| p.readonly()) {
        return Err(anyhow!("{} is read-only", target.display()));
    }
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos()).unwrap_or(0);
    let mut tmp = target.clone().into_os_string();
    tmp.push(format!(".raya-{}-{nonce}.tmp", std::process::id()));
    let tmp = std::path::PathBuf::from(tmp);
    let done = (|| -> Result<()> {
        std::fs::write(&tmp, text)?;
        if let Some(p) = perms {
            std::fs::set_permissions(&tmp, p)?;
        }
        std::fs::rename(&tmp, &target)?;
        Ok(())
    })();
    if done.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    done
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
// you or done, so its task card moves. Does nothing outside a Raya terminal. Turn it off
// in Raya's settings (Raya then deletes this file); deleting it by hand is fine too.
import { writeFileSync } from "node:fs";

export const RayaStatus = async () => {
  const file = process.env.RAYA_STATUS_FILE;
  if (!file || process.env.RAYA_AGENT !== "opencode") return {};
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

/// The command Antigravity runs when a turn ends: `sh` on Linux and WSL, `cmd.exe` on
/// Windows. Prints nothing and always succeeds.
fn agy_command(windows: bool) -> String {
    if windows {
        format!(r#"(if "%RAYA_AGENT%"=="agy" if defined {MARK} (<nul set /p =done>"%{MARK}%")) & exit /b 0"#)
    } else {
        format!("[ \"$RAYA_AGENT\" = agy ] && [ -n \"${MARK}\" ] && printf done > \"${MARK}\"; exit 0")
    }
}

/// Antigravity's `hooks.json` with Raya's entry in it (Ok(None): nothing to change; Err: not
/// plain JSON, leave it alone). Only "done" has a hook: Antigravity has no event for a
/// permission prompt (its bell covers that), and output covers "working".
pub fn agy_merged(existing: Option<&str>, windows: bool) -> Result<Option<String>> {
    let mut root: Value = match existing.map(str::trim).filter(|t| !t.is_empty()) {
        Some(text) => {
            rewritable(text)?;
            serde_json::from_str(text.trim_start_matches('\u{feff}'))?
        }
        None => json!({}),
    };
    let obj = root.as_object_mut().ok_or_else(|| anyhow!("hooks.json is not an object"))?;
    let ours = json!({ "enabled": true, "Stop": [{ "type": "command", "command": agy_command(windows), "timeout": 5 }] });
    if obj.get(AGY_KEY) == Some(&ours) {
        return Ok(None);
    }
    obj.insert(AGY_KEY.to_string(), ours);
    Ok(Some(serde_json::to_string_pretty(&root)? + "\n"))
}

/// Antigravity's `hooks.json` without Raya's entry. Ok(None): nothing of Raya's in it.
pub fn agy_unmerged(existing: &str) -> Result<Option<String>> {
    rewritable(existing)?;
    let mut root: Value = serde_json::from_str(existing.trim().trim_start_matches('\u{feff}'))?;
    let Some(obj) = root.as_object_mut() else { return Ok(None) };
    if !obj.get(AGY_KEY).is_some_and(|v| v.to_string().contains(MARK)) {
        return Ok(None);
    }
    obj.remove(AGY_KEY);
    Ok(Some(serde_json::to_string_pretty(&root)? + "\n"))
}

fn agy_hooks(loc: &Location) -> Result<String> {
    Ok(host_path(&home(loc)?, ".gemini/config/hooks.json"))
}

/// Puts Raya's entry in this side's Antigravity `hooks.json` (once; later calls change nothing).
pub fn install_antigravity(loc: &Location) -> Result<()> {
    let path = agy_hooks(loc)?;
    let existing = match std::fs::read_to_string(&path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    if let Some(text) = agy_merged(existing.as_deref(), matches!(loc, Location::Windows { .. }))? {
        write_atomic(&path, &text)?;
    }
    Ok(())
}

/// One GitHub Copilot hook: `bash` on Linux and WSL, `powershell` on Windows. Prints nothing.
/// `asks`: only when the notification is a question to the user (Copilot sends the
/// notification's JSON on stdin), not a reminder.
fn copilot_hook(state: &str, asks: bool) -> Value {
    let (bash, powershell) = if asks {
        (
            format!("[ \"$RAYA_AGENT\" = copilot ] && [ -n \"${MARK}\" ] && case \"$(cat)\" in *permission_prompt*|*elicitation_dialog*) printf {state} > \"${MARK}\";; esac; exit 0"),
            format!("if ($env:RAYA_AGENT -eq 'copilot' -and $env:{MARK}) {{ if ([Console]::In.ReadToEnd() -match 'permission_prompt|elicitation_dialog') {{ Set-Content -NoNewline -LiteralPath $env:{MARK} -Value {state} }} }}"),
        )
    } else {
        (
            format!("[ \"$RAYA_AGENT\" = copilot ] && [ -n \"${MARK}\" ] && printf {state} > \"${MARK}\"; exit 0"),
            format!("if ($env:RAYA_AGENT -eq 'copilot' -and $env:{MARK}) {{ Set-Content -NoNewline -LiteralPath $env:{MARK} -Value {state} }}"),
        )
    };
    json!([{ "type": "command", "bash": bash, "powershell": powershell, "timeoutSec": 5 }])
}

/// Raya's own file in `~/.copilot/hooks/` (Copilot loads every `.json` there). Its hooks act
/// only inside a Raya terminal of a Copilot task.
pub fn copilot_hooks_json() -> String {
    let v = json!({
        "version": 1,
        "hooks": {
            // No per-tool hook: it would start a shell on every tool call of every Copilot
            // session, Raya's or not. Typing an answer after "waiting" moves the card back.
            "userPromptSubmitted": copilot_hook("working", false),
            "notification": copilot_hook("waiting", true),
            "agentStop": copilot_hook("done", false),
        }
    });
    serde_json::to_string_pretty(&v).unwrap_or_default() + "\n"
}

/// GitHub Copilot's own folder on the project's side, as the app can open it: `$COPILOT_HOME`
/// when the user set one, else `~/.copilot`.
pub(crate) fn copilot_dir(loc: &Location) -> Result<String> {
    Ok(match loc {
        Location::Windows { .. } => user_env("COPILOT_HOME").unwrap_or_else(|| host_path(&user_home_windows(), ".copilot")),
        Location::Local { .. } => user_env("COPILOT_HOME").unwrap_or_else(|| host_path(&local_home(), ".copilot")),
        Location::Wsl { distro, .. } => {
            static DIRS: OncePerDistro = OncePerDistro::new();
            let dir = DIRS.get(distro, || {
                let dir = wsl_sh(distro, r#"printf %s "${COPILOT_HOME:-$HOME/.copilot}""#, &[])?;
                if dir.starts_with('/') { Ok(dir) } else { Err(anyhow!("no Copilot folder in {distro}")) }
            })?;
            wsl_unc(distro, &dir)
        }
    })
}

fn copilot_hooks(loc: &Location) -> Result<String> {
    Ok(host_path(&copilot_dir(loc)?, &format!("hooks/{COPILOT_HOOKS}")))
}

/// Writes Raya's GitHub Copilot hooks file (only when missing or different).
pub fn install_copilot(loc: &Location) -> Result<()> {
    let path = copilot_hooks(loc)?;
    let text = copilot_hooks_json();
    if std::fs::read_to_string(&path).ok().as_deref() == Some(text.as_str()) {
        return Ok(());
    }
    write_atomic(&path, &text)
}

/// Takes Raya's hooks out of Gemini's settings and deletes the OpenCode plugin and the
/// GitHub Copilot hooks file on one side.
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
    if let Ok(path) = agy_hooks(loc) {
        if let Ok(text) = std::fs::read_to_string(&path) {
            match agy_unmerged(&text) {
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
    remove_skill(loc, &mut errors);
    for path in [opencode_plugin(loc), copilot_hooks(loc)].into_iter().flatten() {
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

/// The skill that tells an agent how to reach the agents linked to it in Raya. Without it an
/// agent knows only the one-time note it got when the link was made, and a skill of another
/// orchestrator installed on the same machine (Maestri, say) wins when the user asks "send
/// this to the other agent". It applies only inside Raya's terminals (`RAYA_TASK_ID` set).
pub const SKILL: &str = r#"---
name: raya
description: Talk to the other coding agents running in Raya - send one a request, ask it a question, wait for its answer, list who you can reach. Use it whenever RAYA_TASK_ID is set in the environment (a terminal opened by the Raya app) and the user asks you to message, ask, delegate to, wait for or check on another agent, or a message says to run `raya plan guide`. Inside Raya, other agent orchestrators (Maestri and the like) cannot reach these agents.
---

# Raya: agents linked to this one

You are running in a terminal of the Raya app (`$RAYA_TASK_ID` is set). The user links
agents in Raya (right-click on a task); the `raya` command reaches the ones linked to you, each working in
its own branch and terminal. Use it for anything about other agents here, never another
orchestrator's command or skill: those do not see Raya's agents.

If `RAYA_TASK_ID` is not set, this skill does not apply.

## Commands

- `raya list`: the agents linked to you and what each is doing now.
- `raya send <name> "request"`: delivers a message and returns at once.
- `raya wait [name...]`: blocks until one of them finishes its turn (or needs the user), then
  prints its final answer. Give the shell call a long timeout (600000 ms).
- `raya ask <name> "question"`: send, then wait for that agent's answer.
- `--max <seconds>` limits how long `wait` and `ask` block (default 540).
- A message of `-` is read from stdin: `printf '%s' "$text" | raya send <name> -` keeps long
  or multi-line text (Markdown, code) intact.

- `raya plan guide`: when your first message mentions a plan or one of Raya's skills
  (Mergulho, Rasante), run this first and follow what it prints.

Names come from `raya list` (with or without `@`). Only an agent's final answer comes back,
so keep requests short and self-contained: say what to do and what to report.

## If the command is not found

`raya` lives in `~/.raya/bin` (on Windows `%USERPROFILE%\.raya\bin`, run through Git Bash),
which Raya puts first on the terminal's PATH. Call it by that full path if your shell lost the
PATH. A sandbox that hides the home folder hides it too: run `raya` outside the sandbox.
"#;

/// Raya's skill folders: `~/.agents/skills` (Codex, Gemini CLI, Antigravity, OpenCode, GitHub
/// Copilot) and `~/.claude/skills` (Claude Code), as the app can write them.
fn skill_files(loc: &Location) -> Result<Vec<String>> {
    let home = home(loc)?;
    Ok([".agents", ".claude"].iter().map(|d| host_path(&home, &format!("{d}/skills/raya/SKILL.md"))).collect())
}

/// Puts Raya's skill where the agents look for skills, on the project's side. Written only
/// when missing or different (an older one is brought up to date; a file the user wrote
/// there, without Raya's name in it, is left alone).
pub fn install_skill(loc: &Location) -> Result<()> {
    for path in skill_files(loc)? {
        match std::fs::read_to_string(&path) {
            Ok(text) if text == SKILL => continue,
            Ok(text) if !text.contains("name: raya") => continue,
            _ => write_atomic(&path, SKILL)?,
        }
    }
    Ok(())
}

/// A skill the user already has, for the list where a request starts.
#[derive(Debug, Clone, serde::Serialize, PartialEq, Eq)]
pub struct UserSkill {
    pub name: String,
    pub description: String,
}

/// The skills on the project's side: the project's own first, then the user's.
pub fn user_skills(project: &Location) -> Result<Vec<UserSkill>> {
    let mut out: Vec<UserSkill> = Vec::new();
    for root in [crate::tasks::host_view(project, project.path()), home(project)?] {
        for d in [".claude/skills", ".agents/skills"] {
            let Ok(dirs) = std::fs::read_dir(host_path(&root, d)) else { continue };
            for e in dirs.flatten().take(200) {
                let Ok(text) = std::fs::read_to_string(e.path().join("SKILL.md")) else { continue };
                if let Some(s) = skill_front(&text).filter(|s| s.name != "raya" && !out.iter().any(|o| o.name == s.name)) {
                    out.push(s);
                }
            }
        }
    }
    Ok(out)
}

fn skill_front(text: &str) -> Option<UserSkill> {
    let text = text.replace("\r\n", "\n");
    let front = text.strip_prefix("---\n")?.split_once("\n---")?.0;
    let field = |k: &str| front.lines().find_map(|l| l.strip_prefix(k)).map(|v| v.trim().trim_matches(['"', '\'']).to_string());
    let name = field("name:").filter(|n| !n.is_empty())?;
    // A description on the lines below ("description: >") is left out rather than half read.
    let description = field("description:").filter(|d| !d.starts_with(['>', '|'])).unwrap_or_default();
    Some(UserSkill { name, description })
}

/// Takes Raya's skill out again (only a file that is Raya's own, and its folder once empty).
fn remove_skill(loc: &Location, errors: &mut Vec<String>) {
    let Ok(files) = skill_files(loc) else { return };
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        if !text.contains("name: raya") || !text.contains("RAYA_TASK_ID") {
            continue;
        }
        if let Err(e) = std::fs::remove_file(&path) {
            errors.push(format!("{path}: {e}"));
            continue;
        }
        if let Some(dir) = std::path::Path::new(&path).parent() {
            let _ = std::fs::remove_dir(dir);
        }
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
    fn a_users_skill_is_read_from_its_front_matter() {
        let s = skill_front("---\r\nname: revisar-api\r\ndescription: \"Revisa rotas\"\r\n---\r\ntexto").unwrap();
        assert_eq!((s.name.as_str(), s.description.as_str()), ("revisar-api", "Revisa rotas"));
        assert_eq!(skill_front("---\nname: x\ndescription: >\n  longa\n---\n").unwrap().description, "");
        assert_eq!(skill_front("# sem cabeçalho"), None);
    }

    #[test]
    fn the_skill_says_when_it_applies() {
        let front = SKILL.strip_prefix("---\n").and_then(|s| s.split_once("\n---\n")).map(|(f, _)| f).unwrap();
        assert!(front.lines().any(|l| l == "name: raya"));
        let desc = front.lines().find_map(|l| l.strip_prefix("description: ")).unwrap();
        // Agents keep descriptions short and refuse some characters (Claude Code: < and >).
        assert!(desc.len() < 1024 && !desc.contains(['<', '>', ':']), "{desc}");
        assert!(desc.contains("RAYA_TASK_ID") && SKILL.contains("raya send") && SKILL.contains("raya wait"));
    }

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
        // Nor one with a number that would come back rounded; digits inside text are fine.
        assert!(gemini_merged(Some(r#"{"big": 123456789012345678901234567890}"#), false).is_err());
        assert!(gemini_merged(Some(r#"{"key": "123456789012345678901234567890"}"#), false).unwrap().is_some());
        // The user's keys keep their order.
        let ordered = gemini_merged(Some(r#"{"zeta": 1, "alpha": 2}"#), false).unwrap().unwrap();
        assert!(ordered.find("zeta").unwrap() < ordered.find("alpha").unwrap());
    }

    #[test]
    #[cfg(unix)]
    fn writing_follows_symlinks_and_keeps_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("raya-write-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("dotfiles")).unwrap();
        let real = dir.join("dotfiles/settings.json");
        std::fs::write(&real, "{}").unwrap();
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o600)).unwrap();
        let link = dir.join("settings.json");
        std::os::unix::fs::symlink(&real, &link).unwrap();
        write_atomic(link.to_str().unwrap(), "{\"a\":1}").unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().file_type().is_symlink());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "{\"a\":1}");
        assert_eq!(std::fs::metadata(&real).unwrap().permissions().mode() & 0o777, 0o600);
        // Read-only: left as it is, and no temporary file stays behind.
        std::fs::set_permissions(&real, std::fs::Permissions::from_mode(0o400)).unwrap();
        assert!(write_atomic(link.to_str().unwrap(), "{}").is_err());
        assert_eq!(std::fs::read_to_string(&real).unwrap(), "{\"a\":1}");
        assert_eq!(std::fs::read_dir(dir.join("dotfiles")).unwrap().count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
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
        // Inside another agent's task (the variable is inherited): still nothing.
        let out = std::process::Command::new("bash").args(["-c", &cmd]).env(MARK, &file).env("RAYA_AGENT", "claude").output().unwrap();
        assert!(out.status.success() && out.stdout.is_empty());
        assert!(!file.exists());
        let out = std::process::Command::new("bash").args(["-c", &cmd]).env(MARK, &file).env("RAYA_AGENT", "gemini").output().unwrap();
        assert!(out.status.success() && out.stdout.is_empty());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "done");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn copilot_hooks_file_has_every_state() {
        let v: Value = serde_json::from_str(&copilot_hooks_json()).unwrap();
        assert_eq!(v["version"], 1);
        assert!(v["hooks"].get("postToolUse").is_none());
        for (event, state) in [("userPromptSubmitted", "working"), ("notification", "waiting"), ("agentStop", "done")] {
            let hook = &v["hooks"][event][0];
            assert_eq!(hook["type"], "command");
            for shell in ["bash", "powershell"] {
                let cmd = hook[shell].as_str().unwrap();
                assert!(cmd.contains(MARK) && cmd.contains("copilot") && cmd.contains(state), "{event} {shell}: {cmd}");
            }
        }
    }

    #[test]
    #[cfg(unix)]
    fn copilot_hooks_are_silent_and_harmless() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("raya-copilot-hook-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("status");
        let v: Value = serde_json::from_str(&copilot_hooks_json()).unwrap();
        let run = |event: &str, agent: &str, stdin: &str| {
            let cmd = v["hooks"][event][0]["bash"].as_str().unwrap().to_string();
            let mut child = std::process::Command::new("bash")
                .args(["-c", &cmd])
                .env(MARK, &file)
                .env("RAYA_AGENT", agent)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            // A hook that does not read its input may be gone before the write.
            let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
            let out = child.wait_with_output().unwrap();
            assert!(out.status.success() && out.stdout.is_empty());
        };
        // Another agent's terminal: nothing.
        run("agentStop", "claude", "{}");
        assert!(!file.exists());
        run("agentStop", "copilot", "{}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "done");
        // A reminder is not a question.
        run("notification", "copilot", r#"{"notification_type":"agent_idle"}"#);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "done");
        run("notification", "copilot", r#"{"notification_type":"permission_prompt","message":"Allow?"}"#);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "waiting");
        run("userPromptSubmitted", "copilot", "{}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "working");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn agy_merge_keeps_the_users_hooks() {
        let mine = r#"{ "lint": { "enabled": true, "PostToolUse": [{ "matcher": "edit", "hooks": [{ "type": "command", "command": "npm run lint" }] }] } }"#;
        for windows in [false, true] {
            let merged = agy_merged(Some(mine), windows).unwrap().unwrap();
            let v: Value = serde_json::from_str(&merged).unwrap();
            assert_eq!(v["lint"]["PostToolUse"][0]["hooks"][0]["command"], "npm run lint");
            assert!(v[AGY_KEY]["Stop"][0]["command"].as_str().unwrap().contains(MARK));
            assert_eq!(agy_merged(Some(&merged), windows).unwrap(), None);
            let clean: Value = serde_json::from_str(&agy_unmerged(&merged).unwrap().unwrap()).unwrap();
            assert_eq!(clean, serde_json::from_str::<Value>(mine).unwrap());
        }
        // A hook of the user's that happens to share the name is not removed.
        assert_eq!(agy_unmerged(r#"{"raya-status": {"enabled": true}}"#).unwrap(), None);
        assert!(agy_merged(Some("{ // mine\n }"), false).is_err());
    }

    #[test]
    #[cfg(unix)]
    fn agy_command_is_silent_and_harmless() {
        let dir = std::env::temp_dir().join(format!("raya-agy-hook-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("status");
        let cmd = agy_command(false);
        let out = std::process::Command::new("sh").args(["-c", &cmd]).env(MARK, &file).env("RAYA_AGENT", "claude").output().unwrap();
        assert!(out.status.success() && out.stdout.is_empty() && !file.exists());
        let out = std::process::Command::new("sh").args(["-c", &cmd]).env(MARK, &file).env("RAYA_AGENT", "agy").output().unwrap();
        assert!(out.status.success() && out.stdout.is_empty());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "done");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
