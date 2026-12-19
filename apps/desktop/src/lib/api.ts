import { invoke, Channel } from "@tauri-apps/api/core";

export type Location =
  | { kind: "windows"; path: string }
  | { kind: "wsl"; distro: string; path: string }
  | { kind: "local"; path: string };

export type Agent = "claude" | "codex" | "gemini" | "opencode" | "shell";
export type Status = "working" | "waiting" | "done" | "idle";

export interface Project {
  id: string;
  name: string;
  location: Location;
  base_branch: string;
  git: boolean;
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
  /** Installed from the Microsoft Store (updates come from the Store). */
  packaged: boolean;
  /** The system Raya runs on. */
  platform?: "windows" | "linux" | "macos";
}

export interface FileChange {
  path: string;
  added: number | null;
  removed: number | null;
  kind: "changed" | "new" | "binary";
}

export interface NewTaskInput {
  project_id: string;
  prompt: string;
  agent: Agent;
  branch: string | null;
  /** True: work on `branch`, which already exists. False: create `branch` as a new branch. */
  existing_branch: boolean;
  install_deps: boolean;
}

export const api = {
  getState: () => invoke<StateView>("get_state"),
  addProject: (path: string, distro: string | null, mode: "init" | "plain" | null = null) =>
    invoke<Project>("add_project", { path, distro, mode }),
  saveSettings: (settings: import("./settings.svelte").Settings) => invoke<void>("save_settings", { settings }),
  removeProject: (projectId: string) => invoke<void>("remove_project", { projectId }),
  createTask: (input: NewTaskInput) => invoke<Task>("create_task", { input }),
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
  ptyKill: (id: string) => invoke<void>("pty_kill", { id }),
  taskChanges: (taskId: string) => invoke<FileChange[]>("task_changes", { taskId }),
  taskDiff: (taskId: string) => invoke<string>("task_diff", { taskId }),
  taskMerge: (taskId: string) => invoke<string>("task_merge", { taskId }),
  taskPr: (taskId: string) => invoke<string>("task_pr", { taskId }),
  openVscode: (taskId: string) => invoke<void>("open_vscode", { taskId }),
  memoryMb: () => invoke<number>("memory_mb"),
  linkCreate: (from: string, to: string) => invoke<LinksPayload>("link_create", { from, to }),
  linkRemove: (id: string) => invoke<void>("link_remove", { id }),
  linksPause: (paused: boolean) => invoke<void>("links_pause", { paused }),
  linkLog: (id: string) => invoke<LinkLogEntry[]>("link_log", { id }),
  listBranches: (projectId: string) => invoke<string[]>("list_branches", { projectId }),
  portOpen: (port: number) => invoke<boolean>("port_open", { port }),
  listeningPorts: () => invoke<number[]>("listening_ports"),
  availableAgents: (projectId: string) => invoke<Agent[]>("available_agents", { projectId }),
};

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
  shell: "Terminal",
};

export function errorText(e: unknown): string {
  return typeof e === "string" ? e : e instanceof Error ? e.message : JSON.stringify(e);
}
