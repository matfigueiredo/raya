# Contributing to Raya

Thanks for helping. Bug reports, ideas and pull requests are all welcome.

- **Found a bug?** [Open a bug report](https://github.com/matfigueiredo/raya/issues/new?template=bug_report.yml).
  The form asks for your system, your Raya version and the agent you were using.
- **Have an idea?** [Open a feature request](https://github.com/matfigueiredo/raya/issues/new?template=feature_request.yml).
- **Want to change something bigger?** Open an issue first, so we can agree on the direction before you write code.

## The one rule: **Raya has to stay light**

Every change is weighed by what it costs in memory and CPU, above all while the app sits idle. In practice:

- **No new dependency without a real need.** If a few lines of our own code do the job, write them.
- **Load new screens lazily**, with a dynamic `import()`, the way the board and the column editor are loaded only
  when opened.
- **Nothing runs while idle**: no timers, polling or background loops when nothing is happening. React to events.
- **Effects in CSS**, not in JavaScript animation loops.

A change that could add memory or CPU at idle needs a measurement, before and after, in the pull request. On Windows,
build a release binary and run `scripts/measure.ps1` from the repository root:

```powershell
cd apps/desktop
npx tauri build --no-bundle    # target/release/raya-desktop.exe
cd ../..
./scripts/measure.ps1
```

The script starts the app with a fresh data folder, waits for it to settle (`-Settle`, 25 s by default), then
reports private memory, working set and idle CPU over a window (`-Window`, 30 s by default) for the app and its
WebView2 processes, and closes it. Run it on your branch and on `master` and paste both results. More on how Raya
keeps its footprint small is in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md#staying-light).

## Build from source

**Windows**: Rust (stable, MSVC), Node 20+, Visual Studio Build Tools (C++, with CMake), LLVM
(`winget install LLVM.LLVM`, for the speech-to-text bindings) and WebView2, which ships with Windows 11. The app also
builds its git helper for Linux: `rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl`.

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
```

How the pieces fit is in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Preview the interface in a browser

For interface work you don't need the whole app. In `apps/desktop`:

```sh
npm run dev
```

Open the address Vite prints (`http://localhost:1420`). The interface runs with sample projects and tasks, so you
can see your change without real agents. A few query parameters open a specific screen:

| Parameter | What it shows |
|---|---|
| `?view=welcome` | the welcome screen |
| *(none)* | Tabs, with the first task open |
| `?view=split` | Tabs split in two, with two tasks side by side |
| `?view=canvas` | Canvas, with two agents, a terminal, a note and a preview |
| `?view=raias` | Lanes, with the first task's terminal open beside the board |
| `?view=raias-cols` | Lanes, with the column editor open |
| `?view=raias-new` / `?view=raias-draft` | the new task dialog / a new Backlog idea |
| `?view=start` | choosing the skill for a request |
| `?view=plan` / `plan-questions` / `plan-tasks` | a plan: the agent reading, its questions, the tasks to start |
| `?view=plan-running` / `plan-found` / `plan-change` | a plan running, a question from an agent, a change to accept |
| `?view=plan-rasante` | what a small change will do, and how it is proved |
| `?lang=en` or `?lang=pt` | the interface language |
| `?update=1` | an available update in Settings |
| `?missing=codex` | an agent shown as not installed in the agent picker |

Parameters combine, for example `?view=canvas&lang=en`.

## Before a pull request

CI runs these on every pull request: `cargo test --workspace` on Linux, `cargo test -p raya-core` on Windows and
the interface type check. Run them on your machine first:

```sh
cd apps/desktop
npm run build                      # once: the Tauri shell embeds apps/desktop/dist when it compiles
npm run check                      # must report 0 errors
cd ../..
cargo test --workspace             # on Windows, `cargo test -p raya-core` is the part CI runs
```

If you touch the WSL bridge or the git helper, run `./scripts/wsl-test.ps1` against a WSL distro with git. It also
prints how long the changes panel takes and how many `wsl.exe` it costs, before and after the helper
(`-Only wsl_measure -Repo /home/you/project` measures on a repository of yours).

Keep pull requests focused on one change, and say in the description what you tested and, if it applies, the
before and after numbers from `scripts/measure.ps1`.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
