# Raya architecture (v0)

> Updated 2026-12-19, after the first working build. v0 targets the author's daily use on Windows 11 + WSL.

## In one sentence

A **Tauri v2** app with its core in **Rust** that opens real terminals (ConPTY on Windows, `wsl.exe` inside ConPTY
for WSL), creates **one git worktree per task**, runs the agent (Claude Code, Codex) inside it, and learns the
agent's state from the agent's own **hooks**.

![Architecture](img/arquitetura-v0.png)

## Decisions

| Topic | Decision | Why |
|---|---|---|
| App shell | Tauri v2 + Rust | Light, no Electron. Small installer, native core. |
| UI | Svelte 5 + TypeScript + Vite | Small runtime, little memory, quick to write. |
| Terminal rendering | xterm.js with the WebGL renderer | Same engine as VS Code; copes with fast agent output. |
| Terminal backend | `portable-pty` (ConPTY) | Same base as WezTerm. WSL terminals run `wsl.exe -d <distro> --cd <dir> --exec …` inside ConPTY. |
| Output to the UI | Tauri binary channel (`ipc::Channel` + raw bytes) | No JSON per chunk; the fast path for streams in Tauri v2. |
| Git and worktrees | The user's own `git` CLI (not libgit2) | Respects their config and credentials; inside WSL it is Linux git. |
| Worktree location | WSL: `~/raya/<project>/<task>` on the Linux disk. Windows: `%USERPROFILE%\raya\<project>\<task>` | The Linux disk avoids slow `/mnt/c` access. |
| Agent state | Claude Code hooks (passed with `claude --settings <file>`) write `working` / `waiting` / `done` to `~/.raya/status/<task>`; the app polls that file (from Windows via `\\wsl.localhost\…`) | Verified on a real machine: `--settings` hooks fire and add to the user's own settings. Simple and works the same on both sides. |
| App data | One JSON file in the app data folder | Enough for v0; move to SQLite when needed. |
| Notifications | `tauri-plugin-notification` (Windows toast), only when the window is not focused | |
| Updates (after v0) | `tauri-plugin-updater` + GitHub Releases | Tauri standard, signed. |

All WSL commands use `wsl.exe --exec` so arguments reach Linux as-is, without being re-parsed by a shell.

## A task's life

1. **Create** (New task dialog): `git worktree add -b <branch> <dir> <base>` on the right side, copy `.env*` from
   the main checkout, reserve a free port (3100–3999), write the per-task Claude settings file.
2. **Start the agent** in a ConPTY with `PORT` and `RAYA_TASK_ID` set (`WSLENV` forwards them into Linux):
   optional dependency install → the agent with the task description as its first message (`claude --settings <file> '…'`,
   `codex '…'`, `gemini --prompt-interactive '…'`, `opencode --prompt '…'`) → a normal login shell when the agent exits.
   Reopening a task resumes it (`claude --continue`, `codex resume --last`, `gemini --resume latest`, `opencode --continue`).
3. **State**: `UserPromptSubmit`/`PostToolUse` → working, `Notification` → waiting for you, `Stop` → done.
   Agents without such hooks (Codex, Gemini CLI, OpenCode) are read from terminal activity instead: output in the
   last 2.5 s means working; silence after that, or a terminal bell (BEL), means waiting for you. Less exact than
   hooks (typing also counts as output), but it works for any CLI agent.
4. **Review**: changes are `git diff --numstat <merge-base>` plus untracked files; "Open in VS Code" runs `code .`
   in the worktree (inside WSL this opens VS Code connected to WSL).
5. **Deliver**: merge into the base branch in the main checkout (refuses if either side has uncommitted work), or
   push and `gh pr create --fill`.
6. **Delete**: `git worktree remove --force`; the branch is kept.

## Repository layout

```
raya/
├─ apps/
│  ├─ desktop/          Tauri app
│  │  ├─ src/           UI (Svelte + TypeScript); `npm run dev` previews it in a browser with sample data
│  │  └─ src-tauri/     Tauri shell in Rust (window, commands, status watcher, memory meter)
│  └─ site/             Static landing page (EN/PT)
├─ crates/
│  ├─ raya-core/        projects, tasks, JSON store, git, WSL bridge, launch commands, agent hooks
│  └─ raya-pty/         terminals (ConPTY)
└─ docs/
```

Logic lives in the crates, outside the Tauri shell, so it can be tested without a window
(`crates/raya-core/tests/wsl_smoke.rs` runs a full task round trip against a real WSL distro).

## The 100 MB goal

- On Windows, Tauri uses **WebView2**, a multi-process Chromium. Published numbers for idle Tauri apps on Windows
  sit around 70–120 MB including WebView2. Orca (Electron) has been measured at 400–800 MB with a few agents.
- The status bar shows Raya's own memory: its process plus the WebView2 processes it started, not the terminals.
- Tactics from day one: one window and one WebView, terminal scrollback capped at 5,000 lines, no heavy UI framework.
- If real use lands far above the goal, the next step is drawing terminals in Rust (wgpu) and keeping the WebView
  for panels only. Measure first.

## Known risks

1. Real memory use under load (see above).
2. ConPTY quirks on older Windows builds; Windows 11 is the v0 target.
3. WSL2 forwards `localhost` to Windows by default; unusual network modes may need manual port forwarding.

## Not in v0

Canvas view, hook-level status for Codex / Gemini / OpenCode, split view, signed installer and auto-update, native Linux, per-task databases,
SSH/remote machines, mobile companion. All tracked as P1/P2 on the board.
