<p align="center">
  <a href="https://useraya.io"><img src="apps/site/assets/raya-128.png" alt="Raya" width="88" /></a>
</p>

<h1 align="center">Raya</h1>

<p align="center">Run several coding agents in parallel, each one in its own lane.</p>

<p align="center">
  <a href="https://github.com/matfigueiredo/raya/tags"><img src="https://img.shields.io/github/v/tag/matfigueiredo/raya?label=version&color=7DD3A8&style=flat-square" alt="Latest version" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-7DD3A8?style=flat-square" alt="License: MIT" /></a>
  <img src="https://img.shields.io/badge/Windows%20%7C%20WSL%20%7C%20Linux-23272F?style=flat-square" alt="Platforms: Windows, WSL and Linux" />
  <img src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri-23272F?style=flat-square" alt="Built with Rust and Tauri" />
</p>

<p align="center">
  <a href="https://useraya.io"><b>Download</b></a> ·
  <a href="#install">Install</a> ·
  <a href="#build-from-source">Build from source</a> ·
  <a href="https://github.com/matfigueiredo/raya/issues/new">Report a bug</a>
</p>

<p align="center">
  <img src="docs/img/board.png" alt="A project's board in Raya: a field to write or say what needs solving, and Backlog, In progress, Waiting for you, Review and Done columns with one card per agent. The projects and their tasks are listed on the left" width="960" />
</p>

## What is Raya

Raya is a light desktop app for running coding agents side by side on **Windows, WSL and Linux**.

Every task gets its own git worktree, branch, port and terminal, so agents work on the same repository without
touching each other's files. Raya shows which agent is working, which one is waiting for you and which one is done,
and takes you from there to the diff, the merge or the pull request.

It works with Claude Code, Codex, Antigravity, OpenCode and GitHub Copilot (and Gemini CLI, for enterprise licences and API keys). It is free, has no account and sends nothing about you
or your code anywhere.

## One place, two distances

The sidebar lists every project with its tasks and terminals, on every screen: click one to jump to it, whichever
project it is in. Hide the sidebar with **Ctrl+Shift+B**. **Ctrl+Shift+L** goes between the board and the terminals.

### The board

Each project has one. Type or say what needs solving, or open a plain terminal in the project folder when that is
all you need. Cards move by themselves: to **In progress** when the agent starts working, to **Waiting for you** when it
asks for something, to **Review** when it finishes.

- Drag a card and it stays where you put it, until that agent starts working again.
- **Backlog** holds ideas with no agent and no branch yet. Drag one to In progress and the agent starts.
- A card shows the agent, its state, the branch, how long it has been in the column and the pull request.
- Click a card to open its terminal.
- Columns are yours: rename, recolor, reorder, add, delete, and choose which agent state fills each one.

### The terminals

One real terminal per task, with the changes beside it: files changed since the task started, the full diff,
**Open in VS Code**, **Merge into main** and **Open PR**.

Split the view (**Ctrl+Shift+D**) to watch two terminals side by side, such as two agents or an agent and its dev
server. Drag the divider to resize; unsplitting keeps both running.

Talk instead of typing: **Talk**, on the board and beside the tabs, (**Ctrl+Shift+Space**) records, and Whisper turns it into
text in the field or the terminal, without pressing Enter. It runs on your computer: the model (60 or 190 MB) is downloaded once,
when you first use it, and the audio never leaves your machine.

<p align="center">
  <img src="docs/img/terminals.png" alt="Raya's terminals: the list of tasks on the left, an agent's terminal in the middle and the changes panel on the right" width="960" />
</p>

### Agents that work together

Right-click a task and choose **Link to other agents**. It becomes the lead: it hands out work to the agents you
pick and gets back only their final answers.

## What a task gets

- **Its own worktree and branch**, created when the task starts, from the base branch or from a branch you already have.
  The folder keeps your project's name, so your prompt reads `shop git:(raya/fix-login)`.
- **Or none at all**: for a quick change, the agent works right in your project folder, on the branch checked out there.
- **Its own port**, reserved for the task and exported to the terminal as `$PORT`, so two dev servers never collide.
- **Your environment**: `.env*` files are copied from the main checkout, and dependencies can be installed before the agent starts.
- **A first message, if you want one**: describe the work and the agent starts on it, or leave it empty and type in the terminal.
- **A session that comes back**: reopening a task resumes the agent where it stopped.
- **A way to ship**: review the diff, merge into the base branch or open a pull request on GitHub (with `gh`) or Azure DevOps (with `az`; without it, its page opens in the browser, filled in).

Raya notifies you when an agent needs you while the app is in the background. The status bar shows how much of your Claude plan's 5-hour session and week is used, as Claude Code reports it. The interface is in English and
Portuguese.

## Supported agents

| Agent | Starts with your message | Reports its state | Resumes |
|---|:-:|:-:|:-:|
| [Claude Code](https://code.claude.com/docs) | ✓ | ✓ | ✓ |
| [Codex](https://github.com/openai/codex) | ✓ | ✓ | ✓ |
| [Antigravity CLI](https://antigravity.google) | ✓ | ✓ | ✓ |
| [Gemini CLI](https://github.com/google-gemini/gemini-cli) (enterprise licences and API keys; listed only when installed) | ✓ | ✓ | ✓ |
| [OpenCode](https://opencode.ai) | ✓ | ✓ | ✓ |
| [GitHub Copilot CLI](https://github.com/github/copilot-cli) | ✓ | ✓ | ✓ |

A task can also be a plain terminal, for any other tool. Raya lists the agents it finds installed. For a WSL project that means installed inside that distro. Pick one that
is missing and Raya installs it with its official installer, in a terminal inside the dialog.

Each agent tells Raya its state through its own hooks or notifications, so cards only move on a real signal. For
Antigravity, Gemini CLI, OpenCode and GitHub Copilot this takes a small entry in their global configuration, which does nothing outside Raya's
terminals. You can turn it off in **Settings**, and Raya removes it.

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

## Quick start

1. **Add a project**: a folder on Windows, a folder inside WSL (`~/code/app`) or a folder on Linux.
2. **Create a task** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>N</kbd>): describe the work and pick the agent.
   Raya creates the worktree and the branch, then starts the agent.
3. **Follow the board**. When a card reaches **Waiting for you**, click it and answer in its terminal.
4. **Review and ship**: open the changes, read the diff, then merge or open a pull request.

<kbd>Ctrl</kbd>+<kbd>K</kbd> searches tasks, projects and commands.

## Build from source

**Windows**: Rust (stable, MSVC), Node 20+, Visual Studio Build Tools (C++, with CMake), LLVM
(`winget install LLVM.LLVM`, for the speech-to-text bindings) and WebView2, which ships with Windows 11.

**Linux** (Debian or Ubuntu): Rust (stable), Node 20+ and

```sh
sudo apt-get install -y libwebkit2gtk-4.1-dev build-essential file libxdo-dev libssl-dev \
  libayatana-appindicator3-dev librsvg2-dev cmake
export WHISPER_DONT_GENERATE_BINDINGS=1   # speech to text: use the bindings whisper-rs ships for Linux
```

Then:

```sh
cd apps/desktop
npm install
npx tauri dev      # run the app
npx tauri build    # installers in target/release/bundle
npm run dev        # the interface alone, in a browser, with sample data
```

Tests:

```sh
cargo test --workspace
cd apps/desktop && npm run check
```

The WSL round trip needs a WSL distro with git:
`cargo test -p raya-core --test wsl_smoke -- --ignored --nocapture`.

### Repository layout

```
apps/desktop    the app: Svelte interface (src) and Tauri shell in Rust (src-tauri)
apps/site       the landing page at useraya.io (static, EN/PT)
crates/         raya-core (projects, tasks, board, git, WSL bridge, agent hooks) and raya-pty (terminals)
docs/           architecture notes
packaging/      Microsoft Store and winget packaging
scripts/        release, packaging, measurement and terminal typing test scripts
```

How the pieces fit is in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Contributing

Bug reports, ideas and pull requests are welcome. [CONTRIBUTING.md](CONTRIBUTING.md) has how to build, preview the
interface in a browser and test before a pull request.

- **Found a bug?** [Open a bug report](https://github.com/matfigueiredo/raya/issues/new?template=bug_report.yml) with
  your system (Windows version, WSL distro or Linux distribution), the agent you were using and what you expected to
  happen.
- **Want to change something bigger?** Open an issue first, so we can agree on the direction before you write code.
- **Before a pull request**, run the tests above. CI runs them on every pull request too.

One rule shapes every change: **Raya has to stay light**. A feature is planned with its cost in memory and CPU, and
`scripts/measure.ps1` measures the app idle before and after.

## Privacy

Raya runs on your computer. It has no account, keeps no credentials and has no telemetry. The only thing it does on
the internet by itself is check useraya.io for a new version. More in the
[privacy page](https://useraya.io/privacy.html).

## Acknowledgements

Raya stands on [Tauri](https://tauri.app), [Svelte](https://svelte.dev), [xterm.js](https://xtermjs.org) and
[portable-pty](https://docs.rs/portable-pty).

## License

Raya is free and open source under the [MIT License](LICENSE).
