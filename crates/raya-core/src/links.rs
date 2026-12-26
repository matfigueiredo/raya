//! Links between agents: a lead agent sends requests to the agents it is linked to and gets
//! their final answers back. Everything travels through small files under `~/.raya/bus`, which
//! works the same inside WSL, on Windows and on Linux, with no network port to open.
//!
//! Per task:
//!   bus/<task>/out/<id>.req   written by the `raya` command (a request)
//!   bus/<task>/in/<id>.txt    written by the app (the reply; first line "ok" or "error")
//!   bus/<task>/notice         a one-time note the lead's next prompt picks up (Claude Code hook)
//!   bus/turns/<task>.json     written by the agent's own hook when it finishes a turn

use crate::exec::{self, host_path};
use crate::model::{Agent, Location, Task};
use crate::tasks::{join, raya_dir, slugify};
use anyhow::Result;
use std::collections::HashMap;

/// Short names agents use for each other (`@cupom-endpoint`), unique, stable by creation order.
pub fn handles(tasks: &[Task]) -> HashMap<String, String> {
    let mut sorted: Vec<&Task> = tasks.iter().collect();
    sorted.sort_by_key(|t| t.created_at);
    let mut taken: HashMap<String, usize> = HashMap::new();
    let mut out = HashMap::new();
    for t in sorted {
        // Small connecting words add length and no meaning: "Corrigir loop no login" → corrigir-loop.
        const SKIP: &[&str] = &["a", "o", "as", "os", "de", "da", "do", "das", "dos", "e", "em", "no", "na", "nos", "nas", "para", "pra", "com", "um", "uma", "the", "of", "to", "an", "and", "in", "on", "for", "with"];
        let slug = slugify(&t.title);
        let words: Vec<&str> = slug.split('-').filter(|w| !SKIP.contains(w)).collect();
        let words = if words.is_empty() { vec!["tarefa"] } else { words };
        let mut base = String::new();
        for w in words.into_iter().take(3) {
            if base.len() + w.len() + 1 > 18 && !base.is_empty() {
                break;
            }
            if !base.is_empty() {
                base.push('-');
            }
            base.push_str(w);
        }
        let n = taken.entry(base.clone()).or_insert(0);
        *n += 1;
        out.insert(t.id.clone(), if *n == 1 { base } else { format!("{base}-{n}") });
    }
    out
}

/// A task's bus folder: (path inside the task's world, path the app can open).
pub fn bus_dir(loc: &Location, task_id: &str) -> Result<(String, String)> {
    let (inside, host) = raya_dir(loc)?;
    Ok((join(loc, &join(loc, &inside, "bus"), task_id), host_path(&host, &format!("bus/{task_id}"))))
}

/// Where an agent's hook drops its end-of-turn report: (inside, as the app can open it).
pub fn turns_file(loc: &Location, task_id: &str) -> Result<(String, String)> {
    let (inside, host) = raya_dir(loc)?;
    let dir = join(loc, &join(loc, &inside, "bus"), "turns");
    Ok((join(loc, &dir, &format!("{task_id}.json")), host_path(&host, &format!("bus/turns/{task_id}.json"))))
}

/// Folders and the `raya` command for one side (WSL distro, Windows or Linux). Cheap enough
/// to run at every terminal start, so an update of the app updates the command too.
pub fn prepare(loc: &Location, task_id: &str) -> Result<()> {
    let (_, host) = raya_dir(loc)?;
    for d in ["bin".to_string(), "bus/turns".to_string(), format!("bus/{task_id}/out"), format!("bus/{task_id}/in")] {
        std::fs::create_dir_all(host_path(&host, &d))?;
    }
    let cli = host_path(&host, "bin/raya");
    let text = CLI_SH.replace("\r\n", "\n");
    if !matches!(loc, Location::Wsl { .. }) {
        std::fs::write(&cli, &text)?;
    }
    match loc {
        Location::Windows { .. } => {
            // PowerShell and cmd cannot run the sh script: this runs it with Git Bash.
            std::fs::write(host_path(&host, "bin/raya.cmd"), CLI_CMD)?;
        }
        Location::Wsl { distro, .. } => {
            // Links an agent or a tool opens go to the Windows browser ($BROWSER, see tasks.rs).
            let (inside, _) = raya_dir(loc)?;
            exec::wsl_scripts(distro, &inside, &host, &[("raya", &text), ("raya-open", OPEN_WSL)])?;
        }
        Location::Local { .. } => {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&cli, std::fs::Permissions::from_mode(0o755))?;
            }
        }
    }
    Ok(())
}

/// Only the browser helper, for a plain shell opened before any task terminal on that side.
pub fn prepare_open(loc: &Location) -> Result<()> {
    if let Location::Wsl { distro, .. } = loc {
        let (inside, host) = raya_dir(loc)?;
        std::fs::create_dir_all(host_path(&host, "bin"))?;
        exec::wsl_scripts(distro, &inside, &host, &[("raya-open", OPEN_WSL)])?;
    }
    Ok(())
}

/// `$BROWSER` in Raya's WSL terminals: WSL has no Linux browser to open, so `xdg-open` and
/// the tools that use it (an agent showing a page, a login link) open the Windows one.
pub const OPEN_WSL: &str = "#!/bin/sh\n\
# raya-open: opens links in the Windows default browser (Raya sets it as $BROWSER in WSL).\n\
for u in \"$@\"; do\n\
  case \"$u\" in\n\
    # explorer.exe shows a folder instead when the address has a \"?\" (every sign-in link does)\n\
    http://*|https://*|mailto:*)\n\
      r=$(command -v rundll32.exe || echo /mnt/c/Windows/System32/rundll32.exe)\n\
      \"$r\" url.dll,FileProtocolHandler \"$u\" >/dev/null 2>&1\n\
      continue ;;\n\
    *) p=$(wslpath -w \"$u\" 2>/dev/null) && u=\"$p\" ;;\n\
  esac\n\
  e=$(command -v explorer.exe || echo /mnt/c/Windows/explorer.exe)\n\
  \"$e\" \"$u\" >/dev/null 2>&1\n\
done\n\
exit 0\n";

/// The `raya` command the lead agent runs. POSIX sh: works in WSL and in Git Bash on Windows
/// (which is what Claude Code uses there). It only writes a request file and waits for the reply.
pub const CLI_SH: &str = r#"#!/bin/sh
# raya: message the agents linked to this one in Raya.
usage() {
  cat <<'EOF'
usage:
  raya send <agent> <message>   deliver a message to a linked agent, returns at once
  raya wait [agent...]          block until a linked agent finishes (or needs the user)
  raya ask <agent> <message>    send, then wait for that agent's answer
  raya list                     linked agents and what they are doing
  raya plan guide               how to lead (or work in) the plan of this task
  raya plan ask|agree|tasks|found|keep    show it to the user (JSON on stdin, or --file <path>)
  raya plan prove               let Raya see an agreed situation fail, then hold (JSON)
  raya plan answer              answer the user on the plan's screen (text on stdin, or --file <path>)
options: --max <seconds>        how long wait/ask may block (default 540)
A message of "-" is read from stdin.
EOF
}
if [ -z "$RAYA_TASK_ID" ] || [ ! -d "$HOME/.raya/bus" ]; then
  echo "raya: only works inside a terminal opened by the Raya app" >&2
  exit 2
fi
bus="$HOME/.raya/bus/$RAYA_TASK_ID"
mkdir -p "$bus/out" "$bus/in"
op="$1"
[ $# -gt 0 ] && shift
max=540
to=""
plan_json=""
case "$op" in
  send|ask)
    [ $# -ge 2 ] || { usage >&2; exit 2; }
    to="$1"; shift ;;
  wait|list) ;;
  plan)
    [ $# -ge 1 ] || { usage >&2; exit 2; }
    case "$1" in -h|--help|help) usage; exit 0 ;; esac
    op="plan-$1"; shift
    file=""
    if [ "$1" = "--file" ]; then
      file="$2"
      [ -r "$file" ] || { echo "raya: cannot read $file" >&2; exit 2; }
    fi
    case "$op" in
      plan-guide|plan-keep) set -- --max 30 ;;
      plan-ask|plan-agree|plan-tasks|plan-found|plan-answer|plan-prove)
        if [ -n "$file" ]; then plan_json="$(cat "$file")"; else plan_json="$(cat)"; fi
        # Raya runs the project's tests before it answers.
        if [ "$op" = plan-prove ]; then set -- --max 560; else set -- --max 30; fi ;;
      *) usage >&2; exit 2 ;;
    esac ;;
  -h|--help|help|"") usage; exit 0 ;;
  *) usage >&2; exit 2 ;;
esac
names="$to"
msg=""
while [ $# -gt 0 ]; do
  case "$1" in
    --max) max="$2"; shift 2; continue ;;
  esac
  if [ "$op" = "wait" ]; then names="$names $1"; else msg="${msg:+$msg }$1"; fi
  shift
done
[ "$msg" = "-" ] && msg="$(cat)"
[ -n "$plan_json" ] && msg="$plan_json"
id="$(date +%s)-$$"
tmp="$bus/out/$id.tmp"
{
  printf 'op=%s\n' "$op"
  printf 'to=%s\n' "$(echo $names | sed 's/@//g')"
  printf 'max=%s\n\n' "$max"
  printf '%s' "$msg"
} > "$tmp"
mv "$tmp" "$bus/out/$id.req"
reply="$bus/in/$id.txt"
limit=$(( (max + 20) * 2 ))
n=0
while [ ! -f "$reply" ]; do
  sleep 0.5
  n=$((n + 1))
  if [ "$n" -gt "$limit" ]; then
    rm -f "$bus/out/$id.req"
    echo "raya: no reply from the Raya app (is it open?)" >&2
    exit 3
  fi
done
status="$(head -n 1 "$reply")"
tail -n +2 "$reply"
rm -f "$reply"
[ "$status" = "ok" ]
"#;

/// `raya` for PowerShell and cmd on Windows: hands over to the sh script through Git Bash.
pub const CLI_CMD: &str = "@echo off\r\nsetlocal\r\nset \"RAYA_BASH=%ProgramFiles%\\Git\\bin\\bash.exe\"\r\nif not exist \"%RAYA_BASH%\" set \"RAYA_BASH=%LocalAppData%\\Programs\\Git\\bin\\bash.exe\"\r\nif not exist \"%RAYA_BASH%\" (echo raya: Git Bash not found; install Git for Windows 1>&2 & exit /b 2)\r\n\"%RAYA_BASH%\" \"%~dp0raya\" %*\r\n";

#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: String,
    pub op: String,
    pub to: Vec<String>,
    pub max_secs: u64,
    pub text: String,
}

/// Reads a `.req` file: a few `key=value` lines, a blank line, then the message.
pub fn parse_request(id: &str, raw: &str) -> Request {
    let raw = raw.replace("\r\n", "\n");
    let (head, text) = raw.split_once("\n\n").unwrap_or((raw.as_str(), ""));
    let mut req = Request { id: id.to_string(), op: String::new(), to: vec![], max_secs: 540, text: text.trim().to_string() };
    for line in head.lines() {
        match line.split_once('=') {
            Some(("op", v)) => req.op = v.trim().to_string(),
            Some(("to", v)) => req.to = v.split_whitespace().map(|s| s.trim_start_matches('@').to_lowercase()).collect(),
            Some(("max", v)) => req.max_secs = v.trim().parse().unwrap_or(540).clamp(5, 3600),
            _ => {}
        }
    }
    req
}

/// The final answer in an end-of-turn report, for the agents whose hooks give it.
pub fn answer_from_turn(agent: Agent, json: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(json.trim_start_matches('\u{feff}')).ok()?;
    let keys: &[&str] = match agent {
        Agent::Claude => &["last_assistant_message"],
        Agent::Codex => &["last-assistant-message", "last_assistant_message"],
        Agent::Gemini => &["prompt_response"],
        _ => &["last_assistant_message"],
    };
    keys.iter().find_map(|k| v.get(*k).and_then(|x| x.as_str()).map(str::to_string))
}

/// Whether the app learns exactly when this agent finishes, and its final text.
/// The others are read from their screen (marked as approximate).
pub fn exact_answers(agent: Agent, loc: &Location) -> bool {
    match agent {
        Agent::Claude => true,
        Agent::Codex => loc.is_unix(),
        _ => false,
    }
}

/// A screen that is asking the user something: typing a message plus Enter into it could
/// answer the question, so nothing is delivered while it shows.
pub fn screen_asks_user(screen: &str) -> bool {
    let tail: String = screen.lines().rev().filter(|l| !l.trim().is_empty()).take(14).collect::<Vec<_>>().join("\n").to_lowercase();
    const SIGNS: &[&str] = &[
        "do you want to", "allow ", "approve", "(y/n)", "[y/n]", "yes, and", "yes, allow",
        "proceed?", "permission", "permitir", "deseja ", "press enter to", "trust the files",
    ];
    SIGNS.iter().any(|s| tail.contains(s))
}

/// Keeps a reply short for the lead: the first `max` characters, the rest stays in a file.
pub fn clip(text: &str, max: usize) -> (String, bool) {
    let text = text.trim();
    if text.chars().count() <= max {
        return (text.to_string(), false);
    }
    let cut: String = text.chars().take(max).collect();
    (cut.trim_end().to_string(), true)
}

/// What a message looks like when it lands in the other agent's input.
pub fn delivered_text(from_handle: &str, text: &str) -> String {
    format!("[from @{from_handle} via Raya; your final reply goes back to them] {}", text.trim())
}

/// The one-time note the lead gets with its next prompt (about 70 tokens).
pub fn lead_notice(targets: &[(String, String)]) -> String {
    if targets.is_empty() {
        return "[Raya] You are no longer linked to other agents; the `raya` command has nothing to reach.".into();
    }
    let list = targets.iter().map(|(h, a)| format!("@{h} ({a})")).collect::<Vec<_>>().join(", ");
    format!(
        "[Raya] You can delegate to {list}, each in its own branch and terminal. \
         Shell commands: `raya send <name> \"request\"` (returns at once), `raya wait` (blocks until one finishes; \
         give the shell call a 600000 ms timeout), `raya ask <name> \"question\"` (send + wait). \
         Only their final answer comes back. Keep requests short and self-contained. \
         Use `raya` for them, not another orchestrator's tool: nothing else reaches Raya's agents."
    )
}

/// Rough token count used for the link counters (about 4 characters per token).
pub fn approx_tokens(text: &str) -> u64 {
    (text.chars().count() as u64).div_ceil(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: &str, title: &str, at: u64) -> Task {
        Task {
            id: id.into(),
            project_id: "p".into(),
            title: title.into(),
            prompt: String::new(),
            branch: String::new(),
            worktree: String::new(),
            agent: Agent::Claude,
            port: 3100,
            install_deps: false,
            created_at: at,
            started: false,
            own_session: true,
            draft: None,
            column: String::new(),
            column_since: 0,
            pinned: false,
            pr: None,
            in_project: false,
            after: None,
            repos: vec![],
        }
    }

    #[test]
    fn handles_are_short_and_unique() {
        let h = handles(&[
            task("a", "Cupom de desconto no checkout", 1),
            task("b", "Cupom de desconto", 2),
            task("c", "***", 3),
            task("d", "Corrigir loop no login", 4),
        ]);
        assert_eq!(h["a"], "cupom-desconto");
        assert_eq!(h["b"], "cupom-desconto-2");
        assert_eq!(h["c"], "tarefa");
        assert_eq!(h["d"], "corrigir-loop");
    }

    #[test]
    fn reads_requests() {
        let r = parse_request("1-2", "op=ask\nto=@API web\nmax=99999\n\nline one\nline two\n");
        assert_eq!(r.op, "ask");
        assert_eq!(r.to, vec!["api", "web"]);
        assert_eq!(r.max_secs, 3600);
        assert_eq!(r.text, "line one\nline two");
    }

    #[test]
    fn reads_answers() {
        assert_eq!(answer_from_turn(Agent::Claude, r#"{"last_assistant_message":"PRONTO","session_id":"x"}"#).as_deref(), Some("PRONTO"));
        assert_eq!(answer_from_turn(Agent::Codex, r#"{"type":"agent-turn-complete","last-assistant-message":"ok"}"#).as_deref(), Some("ok"));
        assert_eq!(answer_from_turn(Agent::Claude, "not json"), None);
    }

    #[test]
    fn spots_questions_on_screen() {
        assert!(screen_asks_user("Bash command\n  npm install\nDo you want to proceed?\n❯ 1. Yes\n  2. No"));
        assert!(!screen_asks_user("● Done. 4 tests passing.\n> "));
    }
}
