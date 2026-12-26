import { invoke, Channel } from "@tauri-apps/api/core";

export type Location =
  | { kind: "windows"; path: string }
  | { kind: "wsl"; distro: string; path: string }
  | { kind: "local"; path: string };

export type Agent = "claude" | "codex" | "gemini" | "opencode" | "copilot" | "antigravity" | "shell";
export type Status = "working" | "waiting" | "done" | "idle";

/** What moves cards into a column by itself (null: only the user does). */
export type ColumnRule = "note" | "working" | "waiting" | "done";

export interface Column {
  /** Built-in columns: "backlog", "progress", "waiting", "review", "done". Empty when creating one. */
  id: string;
  /** Empty for a built-in column the user has not renamed: show its translated name. */
  name: string;
  /** "#rgb", "#rrggbb" (or with alpha). */
  color: string;
  rule: ColumnRule | null;
}

export interface Board {
  columns: Column[];
}

export interface Project {
  id: string;
  name: string;
  location: Location;
  base_branch: string;
  git: boolean;
  board: Board;
  /** A folder without git of its own that groups repositories one level down (front, back…). */
  repos?: SubRepo[];
}

/** A repository directly inside a project folder that groups several. */
export interface SubRepo {
  dir: string;
  /** The branch its tasks start from, and merge back into. */
  base_branch: string;
}

/** A folder that groups repositories (no git of its own). */
export const isMulti = (p: Project | null | undefined): boolean => !!p && !p.git && (p.repos?.length ?? 0) > 0;
/** Git features apply: a repository, or a folder of repositories. */
export const hasGit = (p: Project | null | undefined): boolean => !!p && (p.git || isMulti(p));
/** The base branch's name to show: the project's, or its repositories' when they all share one. */
export function baseName(p: Project | null | undefined, fallback: string): string {
  if (!p) return fallback;
  if (p.git) return p.base_branch || fallback;
  const names = new Set((p.repos ?? []).map((r) => r.base_branch));
  return names.size === 1 ? [...names][0] : fallback;
}

export type PrState = "draft" | "open" | "merged" | "closed";

export interface PrInfo {
  number: number;
  state: PrState;
  url: string;
  /** Seconds since 1970. */
  checked_at: number;
}

/** A backlog idea that has not started: the branch choice saved with it. */
export interface Draft {
  branch: string | null;
  existing_branch: boolean;
  install_deps: boolean;
}

export interface Task {
  id: string;
  project_id: string;
  title: string;
  prompt: string;
  branch: string;
  worktree: string;
  agent: Agent;
  port: number;
  install_deps: boolean;
  created_at: number;
  started: boolean;
  /** Set while the card is only an idea: no branch, worktree or port yet (branch and worktree are ""). */
  draft: Draft | null;
  /** Column id in the project's board ("" only for a moment after an upgrade). */
  column: string;
  /** When the card entered its column (seconds since 1970). */
  column_since: number;
  /** Moved by hand: a finished turn does not move it; new work does. */
  pinned: boolean;
  pr: PrInfo | null;
  /** Works right in the project folder, on the branch checked out there (no worktree of its own). */
  in_project: boolean;
  /** In a folder of repositories: those this task has a copy of (folders inside `worktree`), with their bases. */
  repos?: SubRepo[];
  /** Waits for another task to reach the base branch (a backlog card then starts by itself). */
  after?: { task: string; base: string } | null;
}

/** Event `task-column`: a card moved (or lost its hand-placed mark). */
export interface TaskColumnEvent {
  task_id: string;
  column: string;
  column_since: number;
  pinned: boolean;
}

/** Event `task-pr`: the pull request of a task's branch changed. */
export interface TaskPrEvent {
  task_id: string;
  pr: PrInfo | null;
}

// ---------- Plans: a request becomes questions, then tasks, each with its agent ----------
export type Skill = "rasante" | "mergulho";
export interface Fact {
  text: string;
  source: string;
}
export interface Question {
  id: string;
  text: string;
  options: { text: string; note: string }[];
  /** Index of the option the agent would pick. */
  recommended: number | null;
  /** null: on the screen now. */
  answer: string | null;
}
export interface PlanTask {
  key: string;
  title: string;
  what: string;
  proofs: string[];
  /** Keys of the tasks that must reach the base branch first. */
  after: string[];
  agent: Agent | null;
  /** The card made from it, once the plan started. */
  task_id: string | null;
  base: string;
  landed: boolean;
  /** The last thing its agent said at the end of a turn, in Markdown. */
  report?: string;
}
/** One message on the plan's screen. The agent's are Markdown. */
export interface Said {
  user: boolean;
  text: string;
}
/** A note of the user: words, files (paths as the agent sees them), or both. */
export interface Note {
  id: string;
  text: string;
  files: string[];
  /** Only the user's: no agent has it. */
  private: boolean;
}
export interface Plan {
  id: string;
  project_id: string;
  title: string;
  ask: string;
  skill: Skill;
  lang: string;
  agent: Agent;
  /** The task whose agent interviews (in Rasante, the one that does the work too). */
  lead: string;
  phase: "talking" | "ready" | "running";
  created_at: number;
  known: Fact[];
  assumed: Fact[];
  open: Fact[];
  questions: Question[];
  /** Rasante: what will change, how it is proved, what is left out. */
  change: string;
  proofs: string[];
  /** The project's test commands: starting the plan lets Raya run them. */
  tests: string[];
  out: Fact[];
  tasks: PlanTask[];
  /** An agent found something that may change the plan. */
  finding?: { by: string; found: string; question: Question } | null;
  /** A new list of tasks, waiting for the user's yes. */
  proposal?: PlanTask[] | null;
  context: Note[];
  /** What was said after the request, in order. */
  talk: Said[];
  /** Rasante: how much of `talk` came before the user said to start. */
  before: number;
}
/** What a decision left behind: cards made or changed, cards gone, cards to start now. */
export interface PlanStep {
  plans: Plan[];
  tasks: Task[];
  gone: string[];
  start: string[];
}
/** One agreed sentence, tied to a test Raya runs again when the base branch moves. */
export interface Deal {
  id: string;
  project_id: string;
  plan_id: string;
  plan: string;
  text: string;
  state: "open" | "holds" | "broken" | "sent" | "unproven" | "changed" | "unsure" | "look" | "seen" | "retired";
  proof: { file: string; test: string; red_said: string } | null;
  /** A picture for the user to judge. */
  look: { ok: boolean | null } | null;
  /** What the last run on the base branch printed, when it did not hold. */
  said: string;
  broke: { task: string; subject: string } | null;
  /** The task whose agent was asked to put it right. */
  sent: string | null;
  /** The task whose agent can: null when it was deleted. */
  helper: string | null;
}
export interface Deals {
  list: Deal[];
  /** Test commands an agent wants Raya to run, waiting for the user. */
  asks: { project_id: string; run: string }[];
  /** Projects being checked now. */
  checking: string[];
}
export interface UserSkill {
  name: string;
  description: string;
}

export interface LinkView {
  id: string;
  /** The lead: it can message `to`. */
  from: string;
  to: string;
  msgs: number;
  tokens: number;
}

export interface LinksPayload {
  links: LinkView[];
  /** Task id -> the short name agents use for it (@name). */
  handles: Record<string, string>;
}

export interface LinkLogEntry {
  dir: "to" | "from";
  text: string;
  tokens: number;
  at: number;
}

export interface StateView {
  projects: Project[];
  tasks: Task[];
  statuses: Record<string, Status>;
  distros: string[];
  settings: import("./settings.svelte").Settings;
  links: LinkView[];
  handles: Record<string, string>;
  links_paused: boolean;
  plans: Plan[];
  /** Installed from the Microsoft Store (updates come from the Store). */
  packaged: boolean;
  /** The system Raya runs on. */
  platform?: "windows" | "linux" | "macos";
  deals?: Deals;
}

export interface FileChange {
  path: string;
  added: number | null;
  removed: number | null;
  kind: "changed" | "new" | "binary";
  /** In a folder of repositories: the repository the file is in (`path` is inside it). */
  repo?: string;
}

export interface NewTaskInput {
  project_id: string;
  prompt: string;
  agent: Agent;
  branch: string | null;
  /** True: work on `branch`, which already exists. False: create `branch` as a new branch. */
  existing_branch: boolean;
  install_deps: boolean;
  /** True: only write the idea down (use api.createDraft). */
  draft?: boolean;
  /** True: right in the project folder, on its current branch (no worktree, no new branch). */
  in_project?: boolean;
  /** A backlog card that starts by itself once this task reaches the base branch. */
  after?: string | null;
}

/** Where a project's tasks stand against its base branch. */
export interface BaseStatus {
  /** Task id → commits the base has that the task's branch does not (only tasks behind). */
  behind: Record<string, number>;
  /** Backlog cards whose awaited task arrived: start them now. */
  ready: string[];
  /** Working tasks whose agent was just told the awaited task arrived. */
  told: string[];
  /** Cards that stopped waiting because the awaited task was deleted. */
  stopped?: string[];
}
export type SyncOutcome = "merged" | "conflict" | "dirty";

/** One limit window: percent used and when it starts over (seconds since 1970). */
export interface UsageWindow {
  used: number;
  resets_at: number;
}
export interface ClaudeUsage {
  /** The 5-hour session limit. */
  session: UsageWindow | null;
  /** The weekly limit. */
  week: UsageWindow | null;
  updated: number;
}

export interface StartOptions {
  /** null: the branch choice saved with the idea. "" or a name: like the new-task dialog. */
  branch: string | null;
  existing_branch: boolean;
  install_deps: boolean;
  in_project?: boolean;
}

/** A note: its file name, and where it is as the task's terminal names it. */
export interface MdFile {
  name: string;
  path: string;
}

export const api = {
  getState: () => invoke<StateView>("get_state"),
  addProject: (path: string, distro: string | null, mode: "init" | "plain" | null = null) =>
    invoke<Project>("add_project", { path, distro, mode }),
  saveSettings: (settings: import("./settings.svelte").Settings) => invoke<void>("save_settings", { settings }),
  removeProject: (projectId: string) => invoke<void>("remove_project", { projectId }),
  createTask: (input: NewTaskInput) => invoke<Task>("create_task", { input }),
  /** Writes an idea down as a backlog card (nothing on disk until it starts). */
  createDraft: (input: Pick<NewTaskInput, "project_id" | "prompt" | "agent"> & Partial<NewTaskInput>) =>
    invoke<Task>("create_task", {
      input: { branch: null, existing_branch: false, install_deps: false, ...input, draft: true },
    }),
  /** Edits an idea that has not started. An empty title comes from the prompt's first line. */
  updateDraft: (taskId: string, title: string, prompt: string, agent: Agent) =>
    invoke<Task>("task_update_draft", { taskId, title, prompt, agent }),
  /** Renames a task (its branch and folder keep their names). An empty title changes nothing. */
  renameTask: (taskId: string, title: string) => invoke<Task>("task_rename", { taskId, title }),
  /** The language of the texts the backend writes itself (notifications). */
  setLanguage: (lang: string) => invoke<void>("set_language", { lang }),
  /** Starts an idea: branch, worktree, port; moves it to the working column. Errors if already starting. */
  startTask: (taskId: string, opts: StartOptions) =>
    invoke<Task>("task_start", {
      taskId,
      branch: opts.branch,
      existingBranch: opts.existing_branch,
      installDeps: opts.install_deps,
      inProject: opts.in_project ?? false,
    }),
  /** Moves a card by hand (pins it). An idea cannot go to a working/waiting/done column: start it. */
  moveTask: (taskId: string, columnId: string) => invoke<Task>("task_move", { taskId, columnId }),
  /** Replaces a project's columns (1 to 12, each rule at most once). */
  setColumns: (projectId: string, columns: Column[]) => invoke<Project>("board_set_columns", { projectId, columns }),
  /** Looks up PRs in the background; changes arrive as `task-pr` events. */
  prStatus: (projectId: string) => invoke<void>("task_pr_status", { projectId }),
  /** Removes Raya's status hooks from Antigravity's and Gemini CLI's settings, its OpenCode plugin and its GitHub Copilot hooks file. */
  agentHooksRemove: () => invoke<void>("agent_hooks_remove"),
  deleteTask: (taskId: string) => invoke<void>("delete_task", { taskId }),
  openTaskTerminal: (taskId: string, termId: string, cols: number, rows: number, onData: Channel<unknown>) =>
    invoke<void>("open_task_terminal", { taskId, termId, cols, rows, onData }),
  openShell: (
    projectId: string,
    taskId: string | null,
    termId: string,
    cols: number,
    rows: number,
    onData: Channel<unknown>,
  ) => invoke<void>("open_shell", { projectId, taskId, termId, cols, rows, onData }),
  ptyWrite: (id: string, data: string) => invoke<void>("pty_write", { id, data }),
  ptyResize: (id: string, cols: number, rows: number) => invoke<void>("pty_resize", { id, cols, rows }),
  /** This much more of a terminal's output was shown: Rust goes on reading it. */
  ptyShown: (id: string, bytes: number) => invoke<void>("pty_shown", { id, bytes }),
  ptyKill: (id: string) => invoke<void>("pty_kill", { id }),
  /** A plain project that became a git repository since: the project and its tasks, updated. */
  projectRefreshGit: (projectId: string) =>
    invoke<{ project: Project; tasks: Task[] } | null>("project_refresh_git", { projectId }),
  /** The Claude plan's usage, from the last report of a Claude task (null: off or none yet). */
  claudeUsage: () => invoke<ClaudeUsage | null>("claude_usage"),
  /** Opens an http(s) address in the default browser. */
  openUrl: (url: string) => invoke<void>("open_url", { url }),
  /** What the task changed. `failed`: the repositories that could not be read, and why. */
  taskChanges: (taskId: string) => invoke<{ files: FileChange[]; failed: string | null }>("task_changes", { taskId }),
  /** A new file (not in git yet) as a diff that adds all of it. */
  newFileDiff: (taskId: string, file: FileChange) => invoke<string>("task_new_file", { taskId, path: file.path, repo: file.repo ?? null }),
  taskDiff: (taskId: string) => invoke<string>("task_diff", { taskId }),
  taskMerge: (taskId: string) => invoke<string>("task_merge", { taskId }),
  baseStatus: (projectId: string) => invoke<BaseStatus>("base_status", { projectId }),
  /** Voice: which model is on disk, and whether this processor can run it. */
  voiceState: () => invoke<{ model: "balanced" | "light" | null; size_mb: number; cpu_ok: boolean }>("voice_state"),
  /** Downloads a voice model; `onEvent` gets `{ got, total }` as it goes. */
  voiceDownload: (model: "balanced" | "light", onEvent: Channel<{ got: number; total: number }>) => invoke<void>("voice_download", { model, onEvent }),
  voiceRemove: () => invoke<void>("voice_remove"),
  /** Audio (32-bit float, mono, 16 kHz) to text. */
  voiceTranscribe: (samples: Float32Array, lang: string, spoken: string) =>
    invoke<string>("voice_transcribe", new Uint8Array(samples.buffer, samples.byteOffset, samples.byteLength), { headers: { "x-lang": lang, "x-spoken": spoken } }),
  /** Markdown notes in a task's folder (or the project's): a new one is `<base>.md`, or `<base>-2.md`... */
  mdCreate: (projectId: string, taskId: string | null, base: string) => invoke<MdFile>("md_create", { projectId, taskId, base }),
  mdList: (projectId: string, taskId: string | null) => invoke<MdFile[]>("md_list", { projectId, taskId }),
  /** The note's text and a stamp of when it was written. */
  mdRead: (projectId: string, taskId: string | null, name: string) => invoke<{ text: string; stamp: string | null }>("md_read", { projectId, taskId, name }),
  /** Saves; with `expected` (the stamp last seen), refuses with MD_CHANGED if someone wrote it since. */
  mdWrite: (projectId: string, taskId: string | null, name: string, text: string, expected: string | null) =>
    invoke<string | null>("md_write", { projectId, taskId, name, text, expected }),
  mdRename: (projectId: string, taskId: string | null, from: string, to: string) => invoke<MdFile>("md_rename", { projectId, taskId, from, to }),
  mdDiscardIfEmpty: (projectId: string, taskId: string | null, name: string) => invoke<void>("md_discard_if_empty", { projectId, taskId, name }),
  /** The last internal error, once, if one happened since the last time (null: none). */
  crashReport: () => invoke<string | null>("crash_report"),
  /** Saves a pasted image on the project's side; answers its path there. */
  /** `keep`: context of a plan, read later too. */
  pasteImage: (projectId: string, bytes: Uint8Array, ext: string, keep = false) => invoke<string>("paste_image", bytes, { headers: { "x-project": projectId, "x-ext": ext, "x-keep": keep ? "1" : "" } }),
  stopWaiting: (taskId: string) => invoke<Task>("task_stop_waiting", { taskId }),
  syncBase: (taskId: string) => invoke<SyncOutcome>("task_sync_base", { taskId }),
  askSync: (taskId: string) => invoke<void>("task_ask_sync", { taskId }),
  taskPr: (taskId: string) => invoke<string>("task_pr", { taskId }),
  /** The task's folder in the system's file manager. */
  openFolder: (taskId: string) => invoke<void>("open_folder", { taskId }),
  openVscode: (taskId: string) => invoke<void>("open_vscode", { taskId }),
  memoryMb: () => invoke<number>("memory_mb"),
  planCreate: (a: { projectId: string; ask: string; skill: Skill; agent: Agent; lang: string; inProject: boolean; installDeps: boolean }) => invoke<PlanStep>("plan_create", a),
  planAttach: (taskId: string, ask: string, skill: Skill, lang: string) => invoke<PlanStep>("plan_attach", { taskId, ask, skill, lang }),
  planAnswer: (planId: string, answers: Record<string, string>) => invoke<PlanStep>("plan_answer", { planId, answers }),
  planSay: (planId: string, text: string) => invoke<PlanStep>("plan_say", { planId, text }),
  planStart: (planId: string, tasks: PlanTask[], proofs: string[], answers: Record<string, string>, installDeps: boolean) =>
    invoke<PlanStep>("plan_start", { planId, tasks, proofs, answers, installDeps }),
  planAnswerFinding: (planId: string, answer: string, keep: boolean) => invoke<PlanStep>("plan_answer_finding", { planId, answer, keep }),
  planChange: (planId: string, apply: boolean, installDeps: boolean) => invoke<PlanStep>("plan_change", { planId, apply, installDeps }),
  planNoteAdd: (planId: string, text: string, files: string[], send: boolean) => invoke<PlanStep>("plan_note_add", { planId, text, files, send }),
  planNoteSend: (planId: string, id: string) => invoke<PlanStep>("plan_note_send", { planId, id }),
  planNoteRemove: (planId: string, id: string) => invoke<PlanStep>("plan_note_remove", { planId, id }),
  dealSend: (id: string) => invoke<Deals>("deal_send", { id }),
  dealRetire: (id: string, retired: boolean) => invoke<Deals>("deal_retire", { id, retired }),
  dealJudge: (id: string, ok: boolean) => invoke<Deals>("deal_judge", { id, ok }),
  dealAgain: (id: string) => invoke<Deals>("deal_again", { id }),
  dealImage: (id: string) => invoke<ArrayBuffer>("deal_image", { id }),
  testAllow: (projectId: string, run: string, yes: boolean) => invoke<Deals>("test_allow", { projectId, run, yes }),
  methodGet: (skill: Skill, lang: string) => invoke<{ text: string; mine: boolean }>("method_get", { skill, lang }),
  /** Empty text: back to Raya's own. */
  methodSet: (skill: Skill, text: string) => invoke<void>("method_set", { skill, text }),
  userSkills: (projectId: string) => invoke<UserSkill[]>("user_skills", { projectId }),
  linkCreate: (from: string, to: string) => invoke<LinksPayload>("link_create", { from, to }),
  linkRemove: (id: string) => invoke<void>("link_remove", { id }),
  linksPause: (paused: boolean) => invoke<void>("links_pause", { paused }),
  linkLog: (id: string) => invoke<LinkLogEntry[]>("link_log", { id }),
  listBranches: (projectId: string) => invoke<string[]>("list_branches", { projectId }),
  portOpen: (port: number) => invoke<boolean>("port_open", { port }),
  listeningPorts: () => invoke<number[]>("listening_ports"),
  availableAgents: (projectId: string) => invoke<Agent[]>("available_agents", { projectId }),
  currentBranch: (projectId: string) => invoke<string>("current_branch", { projectId }),
  /** The official installer of an agent on the project's side (null: none). */
  agentInstallCommand: (projectId: string, agent: Agent) => invoke<string | null>("agent_install_command", { projectId, agent }),
  /** Runs that installer in a terminal; the terminal ends when it is done (event `pty-exit`). */
  agentInstall: (projectId: string, agent: Agent, termId: string, cols: number, rows: number, onData: Channel<unknown>) =>
    invoke<void>("agent_install", { projectId, agent, termId, cols, rows, onData }),
};

/** A path of this computer (a file dropped on the window) as the shell of a project's terminal
 *  takes it: inside WSL, `C:\x` is `/mnt/c/x` and the distro's own files lose their
 *  `\\wsl.localhost\<distro>` start; quoted when it has spaces or shell characters. */
export function shellPath(path: string, loc: Location): string {
  const p = insidePath(path, loc);
  if (!/[\s'"()&;$`!*?[\]{}<>|#~]/.test(p)) return p;
  return loc.kind === "windows" ? `"${p}"` : `'${p.replace(/'/g, `'\\''`)}'`;
}
/** The same path, as the project's programs name it. */
export function insidePath(path: string, loc: Location): string {
  let p = path;
  if (loc.kind === "wsl") {
    const unc = p.match(/^\\\\wsl(?:\.localhost|\$)\\([^\\]+)\\?(.*)$/i);
    const drive = p.match(/^([A-Za-z]):\\(.*)$/);
    if (unc && unc[1].toLowerCase() === loc.distro.toLowerCase()) p = "/" + unc[2].replace(/\\/g, "/");
    else if (drive) p = `/mnt/${drive[1].toLowerCase()}/${drive[2].replace(/\\/g, "/")}`;
  }
  return p;
}

export function locationLabel(loc: Location): string {
  if (loc.kind === "wsl") return `WSL · ${loc.distro}`;
  if (loc.kind === "local") return "Linux";
  return "Windows";
}

export const agentLabel: Record<Agent, string> = {
  claude: "Claude Code",
  codex: "Codex",
  gemini: "Gemini CLI",
  opencode: "OpenCode",
  copilot: "GitHub Copilot",
  antigravity: "Antigravity",
  shell: "Terminal",
};

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
