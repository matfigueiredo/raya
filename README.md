# Raya

Run several AI coding agents in parallel on **Windows and WSL**: each task gets its own git worktree, branch,
port and terminal, and the app tells you which agent is working, which one is waiting for you and which one is done.

Built in Rust with Tauri. Download it at [useraya.io](https://useraya.io).

![Raya v0](docs/img/app-v0.png)

## What v0 does

- **Projects** from a Windows folder or from inside WSL (`~/code/app` or `\\wsl.localhost\Ubuntu\...`).
- **Tasks**: describe the work, pick the agent (Claude Code, Codex, Gemini CLI, OpenCode or a plain terminal; Raya shows which ones are installed) and Raya
  creates a worktree + branch (on the Linux disk for WSL projects), copies `.env*`, reserves a port (`$PORT`),
  optionally installs dependencies, then starts the agent with your description as the first message.
- **Status without reading the terminal**: Claude Code hooks report *working / waiting for you / done*; other
  agents are read from terminal activity (output flowing = working, quiet or a terminal bell = waiting for you).
  Windows notifications when the app is in the background.
- **Real terminals** (ConPTY, xterm.js), as tabs. Reopening a task resumes the agent (`claude --continue`).
- **Changes panel**: files changed since the task started, full diff, open in VS Code, merge into the base branch,
  open a PR (`gh`).
- **Memory** used by Raya itself (app + WebView2) in the status bar.

## Repository layout

```
apps/desktop   Tauri app (Svelte UI + Rust shell)
apps/site      Landing page (static, EN/PT)
crates/        raya-core (projects, tasks, git, WSL bridge), raya-pty (terminals)
docs/          Architecture and design notes
```

## Develop

Requirements: Rust (stable, MSVC), Node 20+, WebView2 (ships with Windows 11), Visual Studio Build Tools (C++).

```powershell
cd apps/desktop
npm install
npx tauri dev      # run the app
npx tauri build    # installer in target/release/bundle/nsis
npm run dev        # UI only, in a browser, with sample data
```

Tests: `cargo test --workspace`. The WSL end-to-end check needs a WSL distro with git:
`cargo test -p raya-core --test wsl_smoke -- --ignored --nocapture`.

See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## License

MIT. See [LICENSE](LICENSE).
