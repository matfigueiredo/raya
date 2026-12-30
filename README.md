<p align="center">
  <a href="https://useraya.io"><img src="apps/site/assets/og.jpg" alt="Raya: run several coding agents in one light, fast app" width="960" /></a>
</p>

<p align="center">
  <a href="https://github.com/matfigueiredo/raya/tags"><img src="https://img.shields.io/github/v/tag/matfigueiredo/raya?label=version&color=7DD3A8&style=flat-square" alt="Latest version" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-7DD3A8?style=flat-square" alt="License: MIT" /></a>
  <img src="https://img.shields.io/badge/Windows%20%7C%20WSL%20%7C%20Linux-23272F?style=flat-square" alt="Platforms: Windows, WSL and Linux" />
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri-23272F?style=flat-square" alt="Built with Rust and Tauri" />
</p>

<p align="center">
  <a href="https://useraya.io"><b>useraya.io</b></a> ·
  <a href="#install">Install</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="CONTRIBUTING.md">Contribute</a>
</p>

# Raya

Raya is a desktop app for running several coding agents at once on Windows, WSL and Linux. Say what you need: Raya
splits it into tasks, gives each one to an agent and calls you when one has a question.

- **Light and fast.** Built in Rust, with no Electron: under 5 MB to download on Windows, and under 1% of
  one processor core when idle.
- **Nobody steps on anybody.** Each task gets its own git worktree, branch, port and terminal.
- **Your agents, your logins.** Claude Code, Codex, Antigravity, OpenCode and GitHub Copilot.
- **Free, open source and private.** No account and no telemetry.

## Install

### Windows 10 and 11

- **[Get it from the Microsoft Store](https://apps.microsoft.com/detail/9NC7S6DTB6CP)**
- Or download the [installer](https://useraya.io/download/Raya-setup.exe)

### Linux (x86_64)

```sh
curl -fsSL https://useraya.io/install.sh | sh
```

The script picks the right package for your distribution. You can also download one yourself:
[.deb](https://useraya.io/download/raya_amd64.deb) · [.rpm](https://useraya.io/download/raya.x86_64.rpm) · [AppImage](https://useraya.io/download/Raya.AppImage)

### What you need

- `git`
- At least one agent installed and signed in, on the same side as your project (inside WSL for WSL projects)
- Optional: the [GitHub CLI](https://cli.github.com) for pull requests (on Azure DevOps, the [Azure CLI](https://learn.microsoft.com/cli/azure/) with its `azure-devops` extension), and VS Code for **Open in VS Code**

Raya updates itself. You can turn that off in Settings.

## How it works

### Three ways to see your agents

- **Lanes**: a board per project. Cards move by themselves when an agent starts, asks you something or finishes, and
  a click opens the terminal beside the board.
- **Tabs**: one terminal per task, with its changes beside it. Split the view to watch two at once.
- **Canvas**: terminals, notes and live previews of your app on a free board. Drag a line between two agents to link them.

**Ctrl+Shift+L** goes from one to the next. The terminals keep running.

<img src="docs/img/lanes.png" alt="Lanes: a board with the columns Backlog, In progress, Waiting for you, Review and Done, and the selected agent's terminal on the right" width="960" />
<img src="docs/img/canvas.png" alt="Canvas: two linked agents, a plain terminal, a note and a preview of the app on a free board" width="960" />

### 1. Say what you need

Press **Plan** in Lanes, or on a task, and type it or talk. Speech becomes text on your computer: the audio never leaves it.

### 2. Answer what matters

Raya reads the code first and asks only what changes the result. Pick an answer or write your own.

<img src="docs/img/questions.webp" alt="Two questions about the request, each with suggested answers and a field to write another one, beside what Raya already knows" width="960" />

### 3. Watch the plan move

Each task goes to one agent, and no agent starts before you say so. If one of them finds something new, it stops and
asks: the plan changes only after your yes.

<img src="docs/img/plan.webp" alt="The plan as a map of tasks, and the question of an agent that found something new" width="960" />

### 4. Step into any terminal

Every agent runs in a real terminal. The sidebar takes you from one project to another. When a task is done, read the
diff, open it in VS Code, merge it or open a pull request on GitHub or Azure DevOps.

<img src="docs/img/terminals.webp" alt="Two agents' terminals side by side, with the projects on the left and the changed files on the right" width="960" />

## Not everything needs a plan

| You want | Raya does |
|---|---|
| Just a terminal | Opens one in the project's folder. No task, no agent, no questions. |
| A small change | The **Rasante** skill agrees with you on what changes and how to prove it. One agent does the work and tests that behavior. |
| A big feature | The **Mergulho** skill interviews you, writes down the decisions and splits the work between agents. |

You can also use a skill of your own, or none. Mergulho is based on the interview skills by
[Matt Pocock](https://github.com/mattpocock/skills) (MIT).

## What a task gets

- **A worktree and a branch**, from the base branch or from one you already have. For a quick change, the agent can work
  right in your project folder instead.
- **A port**, exported to the terminal as `$PORT`, so two dev servers never collide.
- **Your environment**: `.env*` files are copied over, and dependencies can be installed before the agent starts.
- **A session that comes back**: reopening a task resumes the agent where it stopped.

## Supported agents

| Agent | Starts with your message | Reports its state | Resumes |
|---|:-:|:-:|:-:|
| [Claude Code](https://code.claude.com/docs) | ✓ | ✓ | ✓ |
| [Codex](https://github.com/openai/codex) | ✓ | ✓ | ✓ |
| [Antigravity CLI](https://antigravity.google) | ✓ | ✓ | ✓ |
| [Gemini CLI](https://github.com/google-gemini/gemini-cli) (enterprise licences and API keys; listed only when installed) | ✓ | ✓ | ✓ |
| [OpenCode](https://opencode.ai) | ✓ | ✓ | ✓ |
| [GitHub Copilot CLI](https://github.com/github/copilot-cli) | ✓ | ✓ | ✓ |

Raya lists the agents it finds installed and can install a missing one with its official installer. For a project in
WSL, that means installed inside that distro.

Each agent reports its state through its own hooks or notifications. For Antigravity, Gemini CLI, OpenCode and GitHub
Copilot this takes a small entry in their global configuration. Raya also installs one skill, `raya`, which teaches the
agents to talk to the app. Neither does anything outside Raya's terminals. **Settings** lists every file; turn the
integration off there and Raya removes them. Rasante and Mergulho stay inside Raya and are not installed.

## Privacy

Raya runs on your computer. It keeps no credentials and has no telemetry. On its own, it only goes online to check
useraya.io for a new version. More in the [privacy page](https://useraya.io/privacy.html).

## Contributing

Bug reports, ideas and pull requests are welcome. One rule shapes every change: **Raya has to stay light**.

- [Report a bug](https://github.com/matfigueiredo/raya/issues/new?template=bug_report.yml) or
  [suggest a feature](https://github.com/matfigueiredo/raya/issues/new?template=feature_request.yml).
- [CONTRIBUTING.md](CONTRIBUTING.md): build from source, run the tests and measure memory.
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): how the pieces fit.

Raya stands on [Tauri](https://tauri.app), [Svelte](https://svelte.dev), [xterm.js](https://xtermjs.org) and
[portable-pty](https://docs.rs/portable-pty).

## License

[MIT](LICENSE)
