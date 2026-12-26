# Raya architecture

> Updated 2026-12-20, for 0.4.0 (Windows, WSL and Linux).

## In one sentence

A **Tauri v2** app with its core in **Rust** that opens real terminals (ConPTY on Windows, `wsl.exe` inside ConPTY
for WSL, a native PTY on Linux), creates **one git worktree per task**, runs the agent (Claude Code, Codex,
Antigravity, Gemini CLI, OpenCode, GitHub Copilot) inside it, and learns the agent's state from the agent's own **hooks and notifications**.

![Architecture of the first version](img/arquitetura-v0.png)

## Decisions

| Topic | Decision | Why |
|---|---|---|
| App shell | Tauri v2 + Rust | Light, no Electron. Small installer, native core. |
| UI | Svelte 5 + TypeScript + Vite | Small runtime, little memory, quick to write. |
| Terminal rendering | xterm.js with the WebGL renderer | Same engine as VS Code; copes with fast agent output. |
| Terminal backend | `portable-pty` (ConPTY) | Same base as WezTerm. WSL terminals run `wsl.exe -d <distro> --cd <dir> --exec …` inside ConPTY. |
| Output to the UI | Tauri binary channel (`ipc::Channel` + raw bytes) | No JSON per chunk; the fast path for streams in Tauri v2. |
| Large output | At most 1 MB of a terminal's output waits to be shown (`pty_shown`); past that Raya stops reading it and the program waits | Without a limit, a huge `cat` filled the memory, and xterm.js dropped the end of the text. |
| Git and worktrees | The user's own `git` CLI (not libgit2) | Respects their config and credentials; inside WSL it is Linux git. |
| Worktree location | WSL: `~/raya/<project>/<task>/<project folder name>` on the Linux disk. Windows: `%USERPROFILE%\raya\<project>\<task>\<project folder name>` | The Linux disk avoids slow `/mnt/c` access. The last folder keeps the project's own name, so prompts, agents and editors show it; each task's terminals get `COMPOSE_PROJECT_NAME=<project>-<task>` so Docker Compose does not mix tasks up. Outside Raya's terminals (an editor opened by hand, Docker Desktop) Compose would name a task's project like the main folder's: pass `-p` there. A task can also work right in the project folder, on its current branch (`in_project`). |
| Agent state | Each agent reports through its own mechanism into one status file per task (`~/.raya/status/<task>`): `working` / `waiting` / `done`. The app polls that file (from Windows via `\\wsl.localhost\…`). | Exact, and no terminal scraping. See "Agent state" below. |
| App data | One JSON file in the app data folder | Enough for now; move to SQLite when needed. |
| Notifications | `tauri-plugin-notification`, only when the window is not focused | |
| Updates | `tauri-plugin-updater` with a signed feed at `useraya.io/updates/latest.json` | Tauri standard, signed. |

All WSL commands use `wsl.exe --exec` so arguments reach Linux as-is, without being re-parsed by a shell.

### Reading git inside WSL

Looking at a repository (changes, diff, branches, where a task stands against its base) does not start a `wsl.exe` each
time. The first look puts `raya-git-helper` in `~/.raya/bin` of the distro and starts it:
`wsl.exe -d <distro> --exec ~/.raya/bin/raya-git-helper --serve`. It stays open and answers over stdin and stdout.
Everything that changes a repository (worktrees, merge, push) and the terminals still use `wsl.exe` directly.

- **Closed list of operations** (`Ask` in `crates/raya-git-helper/src/lib.rs`), arguments apart, a version in the first
  message. No shell text, no port; it runs only `git`, and only to read (`GIT_OPTIONAL_LOCKS=0`).
- **Four requests at a time**, 30 s each. git is asked to leave, then killed, when time is up or nobody waits anymore
  (another card was picked). Equal requests on their way share one answer.
- **If it ends**, the next look starts it again, after 1, 4 and 15 s. Then it stays off until Raya is opened again and
  the panel says why.
- **It ends with Raya**, however Raya ends: its stdin closes.
- It is a static Linux program (x86-64 and ARM64, about 0.5 MB each) built by `apps/desktop/src-tauri/build.rs` and
  carried inside the Windows app. A binary instead of a `sh` script because ending git with its children, limits and
  several requests at once are plain in Rust and fragile in `sh`.

Projects on Windows and Linux folders run `git` directly, as always.

## A task's life

1. **Create** (New task dialog): `git worktree add -b <branch> <dir> <base>` on the right side, copy `.env*` from
   the main checkout, reserve a free port (3100–3999), write the per-task Claude settings file.
2. **Start the agent** in a terminal with `PORT`, `RAYA_TASK_ID`, `RAYA_STATUS_FILE` and `RAYA_AGENT` set (`WSLENV` forwards them into Linux):
   optional dependency install → the agent with the task description as its first message, when there is one (`claude --settings <file> '…'`,
   `codex '…'`, `gemini --prompt-interactive '…'`, `opencode --prompt '…'`, `copilot --session-id=<task id> --interactive='…'`, `agy --settings <file> --prompt-interactive='…'`) → a normal login shell when the agent exits.
   Reopening a task resumes it (`claude --continue`, `codex resume --last`, `gemini --resume latest`, `opencode --continue`, `copilot --session-id=<task id>`, `agy --continue`).
3. **State**: see "Agent state" below.
4. **Review**: changes are `git diff --numstat <merge-base>` plus untracked files; "Open in VS Code" runs `code .`
   in the worktree (inside WSL this opens VS Code connected to WSL).
5. **Deliver**: merge into the base branch in the main checkout (refuses if either side has uncommitted work), or
   push and `gh pr create --fill`.
6. **Delete**: `git worktree remove --force`; the branch is kept.

## Agent state

Every agent launch gets `RAYA_STATUS_FILE` (where to write) and `RAYA_AGENT` (who is expected to write).

| Agent | How it reports |
|---|---|
| Claude Code | Hooks passed per session with `claude --settings <file>`: `UserPromptSubmit`/`PostToolUse` → working, `Notification` → waiting, `Stop` → done. |
| Codex | `-c notify=…` writes done; approval requests ring the terminal bell → waiting. |
| Antigravity | A `raya-status` entry in `~/.gemini/config/hooks.json` writes done on `Stop`; Raya's sessions get `--settings` with `notifications: true`, so a permission prompt rings the bell → waiting. |
| Gemini CLI | `BeforeAgent` / `AfterAgent` / `Notification` hooks merged into `~/.gemini/settings.json`. |
| OpenCode | A small plugin at `~/.config/opencode/plugins/raya-status.js`. |
| GitHub Copilot | Raya's own hooks file at `~/.copilot/hooks/raya-status.json`: `userPromptSubmitted` → working, `notification` (permission prompt or question) → waiting, `agentStop` → done. Reopening resumes `copilot --session-id=<task id>` when Copilot has that conversation on disk. |

The Antigravity, Gemini, OpenCode and Copilot entries are global files, so they check `RAYA_AGENT` and do nothing outside Raya's
terminals. Settings has a switch that removes them all.

After a report, only what the user does can change the state without a new report: typing an answer after
`waiting`, or pressing Enter after `done`, followed by sustained output, means working again. A plain terminal has
no reports, so its state is a guess from activity, and **a guess never moves a card**.

## The board

Each project has a board (`Project.board`): ordered columns with a name, a color and an optional rule
(`note`, `working`, `waiting`, `done`). The logic is pure Rust in `crates/raya-core/src/board.rs`.

- A reported state moves the card to the column with the matching rule.
- Dragging a card pins it where the user put it. Working or waiting clears the pin; done does not pull a pinned card.
- A draft (a card in a `note` column) has no agent, branch or worktree. Moving it to a column that starts work
  creates them and launches the agent.
- Pull request state comes from `gh`, fetched only while a board shows it.

The board and the tabs share one set of terminals. Going to the board hides them with CSS and never remounts them,
because unmounting would end the terminal process.

## Plans

A request on the board starts with a skill: **Rasante** (a small change, one agent) or **Mergulho** (an interview, then
tasks). The rules are pure Rust in `crates/raya-core/src/plan.rs`; the texts are in `crates/raya-core/src/skills/` and
the user can rewrite them. A plan is saved in the app's state (`AppState.plans`).

- The agent talks to the screen with `raya plan guide|ask|agree|tasks|found|prove|keep|answer`, JSON on standard input, over the same
  files the `raya` command uses for linked agents. The skill comes in the answer to `guide`: it is never installed.
- After showing something, the agent ends its turn. The user's decision is typed into its terminal. Nothing polls and no
  tokens are spent in between.
- The final message of a turn goes to the plan's screen (`Plan.talk`, or `PlanTask.report` for a task's agent), unless the
  agent showed something with a command in that turn. Raya reads it from the end-of-turn report (Claude Code, Codex outside
  Windows); the other agents send it with `raya plan answer`. A request that only asks something ends there.
- The user's notes in a plan (`Plan.context`) are theirs until sent. A note sent is typed to who is on the plan and stays
  in `guide` for the agents that start later. Pasted images live in `~/.raya/context/` for 90 days.
- Every terminal has the switch "Terminal | Plan" beside its name. A task without a plan asks for one there, and its own
  agent leads it (`plan_attach`): one plan per terminal, and the name the user gave stays.
- Rasante: the task's own agent agrees on the change and its proofs, then does it. Mergulho: one agent interviews in the
  project folder without changing files, and its tasks become cards only when the user starts them.
- A task that depends on others waits until their work reaches the base branch (`plans::note_landed`).
- `raya plan found` stops for a question. The interviewer may then propose a new list of tasks, applied only on the
  user's yes.

## Agreements (deals)

Every sentence of a plan's "how it is proved" outlives the plan as a deal (`AppState.deals`, rules in
`crates/raya-core/src/deals.rs`): a test of the project that Raya itself saw fail without the behaviour and pass with it,
run again whenever the base branch moves. No model is called and nothing runs on a timer.

- `raya plan prove`: the agent says which test stands for a sentence, and Raya runs it in the task's folder. It counts as
  proven only as red, then green, with the same test in between. A test that does not build, or that was not found, is
  neither. The test is told apart from the rest of its file (`test_text`), so other changes in the file do not matter.
- The user allows each test command once per project: by starting the plan that names it, or on the agreements' screen.
  What picks one test goes as arguments, never read by a shell.
- What only eyes can judge is a screenshot the user approves (kept in `looks/`, in the app's data folder).
- After a merge (`deals::check`, from the same place that notes landed tasks) the tests run in a checkout of Raya's own,
  `~/.raya/check/<project>/<folder>`, made the first time it is needed: the user's folder is never touched. It installs the
  project's dependencies like a task does, and goes away with the project. Low priority, one project at a time each.
- Before naming anybody: a failing test runs once more; it has to have held on the base branch before; the test has to be
  the one that was proven. Then the first-parent commits since it last held are searched by halves, and the commit is
  matched to a task by its pull request's number or its branch.
- Projects that group several repositories, and folders without git, have no deals yet.

## Repository layout

```
raya/
├─ apps/
│  ├─ desktop/          Tauri app
│  │  ├─ src/           UI (Svelte + TypeScript); `npm run dev` previews it in a browser with sample data
│  │  └─ src-tauri/     Tauri shell in Rust (window, commands, status watcher, memory meter)
│  └─ site/             Static landing page (EN/PT)
├─ crates/
│  ├─ raya-core/        projects, tasks, board, JSON store, git, WSL bridge, launch commands, agent hooks
│  ├─ raya-git-helper/  reads git inside WSL for the Windows app
│  └─ raya-pty/         terminals (ConPTY on Windows, native PTY on Linux)
└─ docs/
```

Logic lives in the crates, outside the Tauri shell, so it can be tested without a window
(`crates/raya-core/tests/wsl_smoke.rs` runs a full task round trip against a real WSL distro, `local_smoke.rs` does the same on the machine's own disk).

## Staying light

- On Windows, Tauri uses **WebView2**, a multi-process Chromium. Published numbers for idle Tauri apps on Windows
  sit around 70–120 MB including WebView2. Orca (Electron) has been measured at 400–800 MB with a few agents.
- The status bar shows Raya's own memory: its process plus the WebView2 processes it started, not the terminals.
- Tactics from day one: one window and one WebView, terminal scrollback capped at 5,000 lines, no heavy UI framework.
- The board and the column editor are loaded only when opened, the per-minute clock runs only while a board is
  visible, and nothing is polled while the window is hidden.
- `scripts/measure.ps1` measures memory and idle CPU. Idle and with no projects, 0.9.0 took 215 MB of private memory
  with its WebView2 processes and 0.78% of one core (one run, while the PC was busy uploading the release). Every feature is measured before and after.
- If real use lands far above that, the next step is drawing terminals in Rust (wgpu) and keeping the WebView
  for panels only. Measure first.

## Known risks

1. Real memory use under load (see above).
2. ConPTY quirks on older Windows builds; Windows 11 is the main target.
3. WSL2 forwards `localhost` to Windows by default; unusual network modes may need manual port forwarding.

## Not yet

Split view, code-signed Windows installer, per-task databases, SSH/remote machines, macOS, mobile companion.
Tracked as issues with P1/P2 labels.
