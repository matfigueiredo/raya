<script lang="ts">
  import { onMount, tick, untrack } from "svelte";
  import { fly, fade } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { ask, open as openDialog } from "@tauri-apps/plugin-dialog";
  import { getCurrentWebview } from "@tauri-apps/api/webview";
  import { Channel } from "@tauri-apps/api/core";
  import { Recorder, MAX_SECONDS } from "./lib/voice.svelte";
  import TerminalView from "./lib/Terminal.svelte";
  import MarkdownView, { saveNotes, whileRenaming } from "./lib/MarkdownView.svelte";
  import NewTaskDialog from "./lib/NewTaskDialog.svelte";
  import AddProjectDialog from "./lib/AddProjectDialog.svelte";
  import DiffModal from "./lib/DiffModal.svelte";
  import SettingsDialog from "./lib/SettingsDialog.svelte";
  import CommandPalette, { type PaletteItem } from "./lib/CommandPalette.svelte";
  import { api, agentLabel, baseName, errorText, hasGit, insidePath, isMulti, locationLabel, shellPath, type ClaudeUsage, type Column, type Deals, type FileChange, type LinkView, type MdFile, type Plan, type PlanStep, type Project, type Status, type Task } from "./lib/api";
  import { settings } from "./lib/settings.svelte";
  import { isPreview } from "./lib/env";
  import { i18n, t, listOf, taskName } from "./lib/i18n.svelte";
  import { loadSettings } from "./lib/settings.svelte";
  import { tip } from "./lib/tip";
  import { brief } from "./lib/plan/brief";
  import { who } from "./lib/plan/deals";
  import { delivered, sideNeeded, waitsUser } from "./lib/plan/map";
  import { platform } from "./lib/platform.svelte";
  import { updater, initUpdater, installUpdate, checkForUpdate, releaseNotes } from "./lib/updater.svelte";

  interface Tab {
    id: string;
    kind: "agent" | "shell" | "md";
    taskId: string | null;
    projectId: string;
    title: string;
    alive: boolean;
    start: (cols: number, rows: number, ch: Channel<unknown>) => Promise<void>;
    /** A Markdown note instead of a terminal: its file, and whether this tab made it. */
    md?: { name: string; path: string; fresh: boolean };
  }
  const win = getCurrentWindow();
  const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const d = (ms: number) => (reduce ? 0 : ms);

  let projects = $state<Project[]>([]);
  let tasks = $state<Task[]>([]);
  let statuses = $state<Record<string, Status>>({});
  let distros = $state<string[]>([]);

  // ---------- Agent links ----------
  let links = $state<LinkView[]>([]);
  let handles = $state<Record<string, string>>({});
  let linksPaused = $state(false);
  /** A link being pulled from a pane's dot, in layer pixels. */
  let collapsed = $state<Record<string, boolean>>({});

  // ---------- Voice: speech to text in the terminal ----------
  // Click (or Ctrl+Shift+Space) to record, again to stop: Whisper turns it into text on this
  // computer, pasted into the terminal that had the keyboard when the recording began, without
  // Enter (the person reads it, then sends it). The model is downloaded once, when asked.
  type VoicePhase = "idle" | "offer" | "downloading" | "recording" | "transcribing";
  let voice = $state<{ phase: VoicePhase; pick: "balanced" | "light"; got: number; total: number; target: string | null }>({
    phase: "idle",
    pick: "balanced",
    got: 0,
    total: 0,
    target: null,
  });
  const recorder = new Recorder();
  /** Said on the board: the words go to its field, not to a terminal. */
  const ASK = "@board";
  /** Said on a plan: the last field used there. */
  const PLAN = "@plan";
  let planSink: ((text: string) => void) | null = null;
  let voicePop = $state({ top: 96, right: 16 });
  async function toggleVoice() {
    if (voice.phase === "recording") return stopVoice();
    if (voice.phase !== "idle") return;
    if (mode === "tabs" && !activeTabId) return say(t("voice.noTerminal"), true);
    try {
      const st = await api.voiceState();
      if (!st.cpu_ok) return say(t("voice.cpu"), true);
      if (!st.model) {
        // Placed against the window: the tab strip scrolls sideways and would cut it off.
        const r = document.querySelector(".voice-btn")?.getBoundingClientRect();
        voicePop = r ? { top: r.bottom + 8, right: Math.max(8, innerWidth - r.right) } : { top: 96, right: 16 };
        voice.phase = "offer";
        return;
      }
    } catch (e) {
      return say(errorText(e), true);
    }
    startVoice();
  }
  async function startVoice() {
    voice.target = mode === "board" ? (openPlan ? PLAN : ASK) : activeTabId;
    try {
      await recorder.start(() => stopVoice());
      voice.phase = "recording";
    } catch (e) {
      voice.phase = "idle";
      const denied = e instanceof DOMException && (e.name === "NotAllowedError" || e.name === "SecurityError");
      say(denied ? t("voice.denied") : e instanceof DOMException && e.name === "NotFoundError" ? t("voice.noMic") : t("voice.micFailed", { e: errorText(e) }), true);
    }
  }
  async function stopVoice() {
    if (voice.phase !== "recording") return;
    voice.phase = "transcribing";
    try {
      const audio = await recorder.stop();
      const text = await api.voiceTranscribe(audio, i18n.lang, settings.voice_language);
      if (!text.trim()) say(t("voice.nothing"));
      else if (voice.target === ASK) setAsk(startTask?.id, joined(asked(startTask?.id), text.trim()));
      else if (voice.target === PLAN) planSink?.(text.trim());
      else if (voice.target && tabs.some((tb) => tb.id === voice.target)) {
        window.dispatchEvent(new CustomEvent("raya:paste", { detail: { id: voice.target, text } }));
      } else say(t("voice.noTerminal"), true);
    } catch (e) {
      voiceError(e);
    } finally {
      voice.phase = "idle";
      voice.target = null;
    }
  }
  async function downloadVoice() {
    voice.phase = "downloading";
    voice.got = 0;
    voice.total = 0;
    const ch = new Channel<{ got: number; total: number }>();
    ch.onmessage = (m) => {
      voice.got = m.got;
      voice.total = m.total;
    };
    try {
      await api.voiceDownload(voice.pick, ch);
      voice.phase = "idle";
      startVoice();
    } catch (e) {
      voice.phase = "offer";
      voiceError(e);
    }
  }
  const voiceKeys = "Ctrl+Shift+Space";
  /** The backend answers voice failures with a code: the message is the window's, in its language. */
  // Markdown notes beside the terminals (the "+" menu, Ctrl+Shift+M).
  let newMenu = $state<{ top: number; left: number; files: MdFile[] | null } | null>(null);
  /** The tab (a note, an agent) or sidebar card (its task's id) whose name is being edited. */
  let renaming = $state<{ id: string; value: string } | null>(null);

  function noteError(e: unknown) {
    const code = errorText(e).trim();
    const known: Record<string, Parameters<typeof t>[0]> = {
      MD_NAME: "md.errName",
      MD_EXISTS: "md.errExists",
      MD_GONE: "md.errGone",
      MD_IO: "md.errIo",
      MD_NOT_STARTED: "md.errNotStarted",
      MD_ENCODING: "md.errEncoding",
    };
    say(known[code] ? t(known[code]) : code, true);
  }

  /** The folder a new note or terminal goes in: the selected task's, or the project's own. */
  function noteHome() {
    const project = selectedProject;
    if (!project) return null;
    return { project, taskId: selectedTask && selectedTask.project_id === project.id ? selectedTask.id : null };
  }

  /** Opens a note in a tab: `file` when it exists, else a new `notas.md` (or `notas-2.md`...). */
  async function openNote(file?: MdFile) {
    newMenu = null;
    const home = noteHome();
    if (!home) {
      addingProject = true;
      return;
    }
    const { project, taskId } = home;
    try {
      const f = file ?? (await api.mdCreate(project.id, taskId, t("md.base")));
      // The same file in any tab (a project's note and a task that works in the project folder
      // share it): that tab, not a second one writing over it.
      const open = tabs.find((tb) => tb.kind === "md" && tb.md?.path === f.path);
      if (open) {
        setActive(open.id);
        return;
      }
      const id = nextTermId();
      tabs.push({ id, kind: "md", taskId, projectId: project.id, title: f.name, alive: true, start: async () => {}, md: { name: f.name, path: f.path, fresh: !file } });
      setActive(id);
    } catch (e) {
      noteError(e);
    }
  }

  // The notes left open come back when Raya opens again: which files, never their words (those
  // are in the files). A note leaves the list when its tab is closed.
  interface SavedNote {
    projectId: string;
    taskId: string | null;
    name: string;
    path: string;
    fresh: boolean;
    /** The tab that had the keyboard. */
    active: boolean;
  }
  const NOTES_KEY = "raya.notes.v1";
  /** False until the saved notes were read: an empty list must not be written over them. */
  let notesBack = $state(false);
  /** Notes whose folder could not be read this time (WSL not answering): kept for the next one. */
  let notesAway = $state<SavedNote[]>([]);
  $effect(() => {
    if (!notesBack) return;
    const open = tabs.flatMap((tb): SavedNote[] => (tb.md ? [{ projectId: tb.projectId, taskId: tb.taskId, ...tb.md, active: tb.id === activeTabId }] : []));
    try {
      localStorage.setItem(NOTES_KEY, JSON.stringify([...open, ...notesAway.filter((n) => !open.some((o) => o.path === n.path))]));
    } catch {
      /* storage off */
    }
  });
  async function reopenNotes() {
    let saved: SavedNote[] = [];
    try {
      const raw = JSON.parse(localStorage.getItem(NOTES_KEY) ?? "[]");
      if (Array.isArray(raw)) saved = raw;
    } catch {
      /* ignore */
    }
    // Its project or its task was deleted: there is nowhere to open it.
    saved = saved.filter((n) => projects.some((p) => p.id === n.projectId) && (!n.taskId || tasks.some((tk) => tk.id === n.taskId && tk.project_id === n.projectId)));
    const folders = new Map<string, Promise<MdFile[] | null>>();
    for (const n of saved) {
      const key = `${n.projectId} ${n.taskId}`;
      if (!folders.has(key)) folders.set(key, api.mdList(n.projectId, n.taskId).catch(() => null));
    }
    const away: SavedNote[] = [];
    let show: Tab | undefined;
    for (const n of saved) {
      const files = await folders.get(`${n.projectId} ${n.taskId}`)!;
      if (!files) {
        away.push({ ...n, active: false });
        continue;
      }
      const f = files.find((x) => x.name === n.name);
      // Not there any more, or opened by hand while the folders were being read.
      if (!f || tabs.some((tb) => tb.md?.path === f.path)) continue;
      const id = nextTermId();
      tabs.push({ id, kind: "md", taskId: n.taskId, projectId: n.projectId, title: f.name, alive: true, start: async () => {}, md: { name: f.name, path: f.path, fresh: !!n.fresh } });
      if (!show || n.active) show = tabs[tabs.length - 1];
    }
    notesAway = away;
    notesBack = true;
    // Where the person left off, unless they already went somewhere else.
    if (show && mode === "tabs" && !selectedTaskId && !tabs.some((tb) => tb.id === activeTabId && !tb.md)) selectTab(show);
  }
  function toggleNewMenu(e: MouseEvent) {
    if (newMenu) {
      newMenu = null;
      return;
    }
    taskMenu = panelMenu = null;
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    newMenu = { top: r.bottom + 6, left: Math.max(8, Math.min(r.left, innerWidth - 308)), files: null };
  }

  async function listNotes() {
    const home = noteHome();
    if (!home || !newMenu) return;
    try {
      const files = await api.mdList(home.project.id, home.taskId);
      if (newMenu) newMenu.files = files;
    } catch (e) {
      newMenu = null;
      noteError(e);
    }
  }

  // A right click on a task (its card, its tab): what can be done with it. `at`: where its
  // name is edited from.
  let taskMenu = $state<{ top: number; left: number; task: Task; at: string } | null>(null);
  function openTaskMenu(e: MouseEvent, task: Task | undefined, at: string) {
    if (!task) return;
    e.preventDefault();
    newMenu = panelMenu = null;
    // From the keyboard (the menu key) there is no pointer: it opens at the card.
    const r = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const [x, y] = e.clientX || e.clientY ? [e.clientX, e.clientY] : [r.left + 24, r.bottom];
    taskMenu = { top: Math.max(8, Math.min(y, innerHeight - 180)), left: Math.max(8, Math.min(x, innerWidth - 238)), task, at };
  }
  /** Runs a choice of the task menu, with the menu already closed. */
  function pick(fn: (task: Task, at: string) => void) {
    const m = taskMenu;
    taskMenu = null;
    if (m) fn(m.task, m.at);
    if (!renaming) focusActiveSoon();
  }

  // The small menus of the task panel: other ways to bring the base in, or to deliver the task.
  let panelMenu = $state<{ kind: "base" | "deliver"; task: Task; right: number; top?: number; bottom?: number } | null>(null);
  function togglePanelMenu(e: MouseEvent, kind: "base" | "deliver", task: Task) {
    if (panelMenu?.kind === kind) {
      panelMenu = null;
      return;
    }
    const b = (e.currentTarget as HTMLElement).getBoundingClientRect();
    const right = innerWidth - b.right;
    newMenu = taskMenu = null;
    panelMenu = b.bottom > innerHeight - 120 ? { kind, task, right, bottom: innerHeight - b.top + 6 } : { kind, task, right, top: b.bottom + 6 };
  }
  function pickPanel(fn: (task: Task) => void) {
    const task = panelMenu?.task;
    panelMenu = null;
    if (task) fn(task);
    focusActiveSoon();
  }
  // It belongs to what is on screen: another task, view or a hidden panel closes it.
  $effect(() => {
    void [selectedTaskId, mode, panelOpen];
    untrack(() => (panelMenu = null));
  });

  // The menus close on a click elsewhere or Escape.
  $effect(() => {
    if (!newMenu && !taskMenu && !panelMenu) return;
    const away = (e: PointerEvent) => {
      if (!(e.target as HTMLElement).closest?.(".new-menu, .new-btn, .more-btn")) newMenu = taskMenu = panelMenu = null;
    };
    const esc = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      // Only this menu: the key is not also typed into the terminal behind it.
      e.preventDefault();
      e.stopPropagation();
      newMenu = taskMenu = panelMenu = null;
      focusActiveSoon();
    };
    window.addEventListener("pointerdown", away, true);
    window.addEventListener("keydown", esc, true);
    return () => {
      window.removeEventListener("pointerdown", away, true);
      window.removeEventListener("keydown", esc, true);
    };
  });

  /** What a tab is called now: its task may have been renamed, or the language changed. */
  function tabTitle(tab: Tab): string {
    if (tab.kind === "md") return tab.title;
    const task = tab.taskId ? tasks.find((tk) => tk.id === tab.taskId) : null;
    if (!task) return tab.title;
    return tab.kind === "agent" ? taskName(task) : `${taskName(task)} · ${t("tabs.terminal")}`;
  }

  function startRename(tab: Tab) {
    if (tab.md) renaming = { id: tab.id, value: tab.md.name.replace(/\.md$/i, "") };
    else if (tab.kind === "agent") renaming = { id: tab.id, value: taskName(tasks.find((tk) => tk.id === tab.taskId)) };
  }

  function commitRename(tab: Tab, value: string) {
    if (tab.md) return renameNote(tab, value);
    return renameTask(tasks.find((tk) => tk.id === tab.taskId), value);
  }

  /** A task's new name. Left empty or as it was, nothing changes. */
  async function renameTask(task: Task | undefined, value: string) {
    renaming = null;
    const to = value.trim();
    if (!task || !to || to === taskName(task)) return;
    try {
      task.title = (await api.renameTask(task.id, to)).title;
    } catch (e) {
      say(errorText(e), true);
    }
  }

  /** A note's new name: the file is renamed on disk, its words saved first. */
  async function renameNote(tab: Tab, value: string) {
    renaming = null;
    if (!tab.md) return;
    let to = value.trim();
    if (!to) return;
    if (!/\.md$/i.test(to)) to += ".md";
    if (to === tab.md.name) return;
    try {
      await whileRenaming(tab.id, async () => {
        const f = await api.mdRename(tab.projectId, tab.taskId, tab.md!.name, to);
        tab.md = { name: f.name, path: f.path, fresh: false };
        tab.title = f.name;
      });
    } catch (e) {
      noteError(e);
    }
  }

  function voiceError(e: unknown) {
    const code = errorText(e).trim();
    const known: Record<string, Parameters<typeof t>[0]> = {
      VOICE_NETWORK: "voice.errNetwork",
      VOICE_CORRUPT: "voice.errCorrupt",
      VOICE_DISK: "voice.errDisk",
      VOICE_BUSY: "voice.errBusy",
      VOICE_CPU: "voice.cpu",
      VOICE_NO_MODEL: "voice.errNoModel",
      VOICE_FAILED: "voice.errFailed",
      VOICE_UNKNOWN_MODEL: "voice.errFailed",
    };
    say(t(known[code] ?? "voice.errFailed"), true);
  }

  // ---------- Sidebar filter ----------
  // "active": tasks working or waiting for you, in every project; "waiting": only those waiting.
  // A filtered list opens every project that has a match, and has its own collapsed state so
  // the one of "all" comes back as it was.
  type SideFilter = "all" | "active" | "waiting";
  const FILTER_KEY = "raya.sideFilter";
  let sideFilter = $state<SideFilter>((["all", "active", "waiting"] as const).find((f) => f === localStorage.getItem(FILTER_KEY)) ?? "all");
  let filterCollapsed = $state<Record<string, boolean>>({});
  function setSideFilter(f: SideFilter) {
    if (f !== sideFilter) filterCollapsed = {};
    sideFilter = f;
    try {
      localStorage.setItem(FILTER_KEY, f);
    } catch {}
  }
  const isCollapsed = (id: string) => (sideFilter === "all" ? collapsed : filterCollapsed)[id] ?? false;
  function setCollapsed(id: string, v: boolean) {
    if (sideFilter === "all") collapsed[id] = v;
    else filterCollapsed[id] = v;
  }
  /** A task that just stopped working stays in a filtered list a few seconds (it does not
   *  vanish from under the pointer), showing what it is now. */
  let lingering = $state<Record<string, true>>({});
  function linger(taskId: string) {
    lingering[taskId] = true;
    setTimeout(() => delete lingering[taskId], 4000);
  }
  const isActive = (st: Status) => st === "working" || st === "waiting";
  function inFilter(taskId: string) {
    if (sideFilter === "all") return true;
    const st = statuses[taskId] ?? "idle";
    return (sideFilter === "active" ? isActive(st) : st === "waiting") || !!lingering[taskId];
  }
  /** Per project: tasks working, tasks waiting for you. */
  let projectCounts = $derived.by(() => {
    const out: Record<string, { w: number; a: number }> = {};
    for (const tk of tasks) {
      const st = statuses[tk.id];
      if (!st || !isActive(st)) continue;
      const c = (out[tk.project_id] ??= { w: 0, a: 0 });
      if (st === "working") c.w++;
      else c.a++;
    }
    return out;
  });
  /** The projects the sidebar lists: all of them, or the ones with a task in the filter. */
  let shownProjects = $derived(sideFilter === "all" ? projects : projects.filter((p) => tasks.some((tk) => tk.project_id === p.id && inFilter(tk.id))));
  let activeTotal = $derived(Object.values(projectCounts).reduce((n, c) => n + c.w + c.a, 0));
  let waitingTotal = $derived(Object.values(projectCounts).reduce((n, c) => n + c.a, 0));

  let tabs = $state<Tab[]>([]);
  let activeTabId = $state<string | null>(null);
  let selectedTaskId = $state<string | null>(null);

  // Closing the window with a note open waits for its last words to reach the file (they are
  // saved a second after the last key). Never for long: the window has to close.
  let noteOpen = $derived(tabs.some((tb) => tb.md));
  $effect(() => {
    if (!noteOpen || isPreview) return;
    const un = win.onCloseRequested(() => Promise.race([saveNotes(), new Promise<void>((done) => setTimeout(done, 2000))]));
    return () => void un.then((f) => f());
  });

  // ---------- Tabs split in two ----------
  // The left and right pane's tabs. The active tab (the one with the keyboard) is always one of
  // them. Splitting only moves panes with CSS: no terminal is ever unmounted, so no process ends.
  let pair = $state<[string, string] | null>(null);
  const SPLIT_KEY = "raya.split";
  /** The divider stays between 20% and 80%, and each half keeps at least 280 px when there is room. */
  function clampRatio(r: number, width = 0) {
    const min = Math.max(0.2, Math.min(0.45, width ? 280 / width : 0));
    return Number.isFinite(r) ? Math.min(1 - min, Math.max(min, r)) : 0.5;
  }
  let splitRatio = $state(clampRatio(Number(localStorage.getItem(SPLIT_KEY)) || 0.5));
  let splitDragging = $state(false);
  /** The half that had the keyboard when the view left Tabs: a tab picked meanwhile goes there. */
  let pairSide: 0 | 1 = 0;
  /** Shows a tab: in the split Tabs view, it takes the place of the half that has the keyboard.
   *  On the board the split is left as the person set it up. */
  function setActive(id: string | null) {
    // Another project's tab: this project's view (tab and split) is kept for when it comes back,
    // and that project's own split returns if the tab is one of its halves.
    const to = id ? tabs.find((tb) => tb.id === id) : undefined;
    const from = tabs.find((tb) => tb.id === activeTabId);
    if (to && to.projectId !== from?.projectId) {
      if (from) views[from.projectId] = { active: activeTabId, pair };
      // The split it was left on, when both halves are still open; a tab outside it takes the
      // place of the half that had the keyboard.
      const left = views[to.projectId];
      const saved = left?.pair?.every((x) => tabs.some((tb) => tb.id === x)) ? left.pair : null;
      pair = !saved || saved.includes(to.id) ? saved : saved[0] === left?.active ? [to.id, saved[1]] : [saved[0], to.id];
      activeTabId = id;
      return;
    }
    if (mode === "tabs" && pair && id && !pair.includes(id)) pair = pair[0] === activeTabId ? [id, pair[1]] : [pair[0], id];
    activeTabId = id;
  }
  /** Per project, the tab and the split it was left on in the tabs view. */
  const views: Record<string, { active: string | null; pair: [string, string] | null }> = {};
  // A tab that takes the keyboard is scrolled into view in the strip (many tabs, or a new one off the edge).
  $effect(() => {
    const id = activeTabId;
    if (mode !== "tabs" || !id) return;
    requestAnimationFrame(() => document.querySelector(`.tab[data-tab="${id}"]`)?.scrollIntoView({ block: "nearest", inline: "nearest" }));
  });
  /** Shown in the tabs view: the active tab, and the other half of the split (of the selected
   *  project: another project's terminals keep running out of sight). */
  const shown = (id: string) =>
    mode === "tabs" ? (id === activeTabId || !!pair?.includes(id)) && tabs.find((tb) => tb.id === id)?.projectId === selectedProject?.id : id === activeTabId;

  let newTaskFor = $state<Project | null>(null);
  /** "draft": jot a task down in Backlog; "start": start a jotted-down task. */
  let newTaskVariant = $state<"new" | "draft" | "start">("new");
  let draftToStart = $state<Task | null>(null);
  /** What was written (or said) on the board, handed to the dialog. */
  let newTaskText = $state("");
  let boardText = $state("");
  function newTask(project: Project | null, variant: "new" | "draft" | "start" = "new", draft: Task | null = null, text = "") {
    if (!project) {
      addingProject = true;
      return;
    }
    newTaskVariant = variant;
    newTaskText = text;
    draftToStart = draft;
    newTaskFor = project;
  }
  let addingProject = $state(false);
  let showSettings = $state(false);
  let showPalette = $state(false);
  const SIDE_KEY = "raya.sidebar";
  let sideOpen = $state(localStorage.getItem(SIDE_KEY) !== "closed");
  const PANEL_KEY = "raya.panel";
  let panelOpen = $state(localStorage.getItem(PANEL_KEY) !== "closed");
  function togglePanel() {
    panelOpen = !panelOpen;
    try {
      localStorage.setItem(PANEL_KEY, panelOpen ? "open" : "closed");
    } catch {}
  }
  // The right column of a plan (notes, what is known): the same button and keys, its own state.
  const PLAN_SIDE_KEY = "raya.planSide";
  let notesOpen = $state(localStorage.getItem(PLAN_SIDE_KEY) !== "closed");
  function toggleNotes(open = !notesOpen) {
    notesOpen = open;
    try {
      localStorage.setItem(PLAN_SIDE_KEY, open ? "open" : "closed");
    } catch {}
  }
  function toggleSide() {
    sideOpen = !sideOpen;
    try {
      localStorage.setItem(SIDE_KEY, sideOpen ? "open" : "closed");
    } catch {}
  }
  let diffView = $state<{ title: string; diff: string; file?: FileChange } | null>(null);

  let changes = $state<FileChange[]>([]);
  let changesError = $state("");
  let busyAction = $state("");
  let memory = $state<number | null>(null);
  let claudeUsage = $state<ClaudeUsage | null>(null);
  const pct = (n: number) => Math.round(n);
  const level = (n: number) => (n >= 95 ? "bad" : n >= 80 ? "warn" : "");
  function usageTip(u: ClaudeUsage): string {
    const lang = i18n.lang === "pt" ? "pt-BR" : "en";
    const time = (s: number) => new Date(s * 1000).toLocaleTimeString(lang, { hour: "2-digit", minute: "2-digit" });
    const day = (s: number) => new Date(s * 1000).toLocaleString(lang, { weekday: "short", hour: "2-digit", minute: "2-digit" });
    const lines = [t("bar.claudeTip")];
    if (u.session) lines.push(t("bar.claudeTipSession", { p: pct(u.session.used), at: time(u.session.resets_at) }));
    if (u.week) lines.push(t("bar.claudeTipWeek", { p: pct(u.week.used), at: day(u.week.resets_at) }));
    lines.push(t("bar.claudeTipRead", { at: time(u.updated) }));
    return lines.join("\n");
  }
  let toast = $state<{ text: string; bad: boolean; n: number } | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | undefined;
  let termCounter = 0;

  // ---------- Where you are: a project's board, or its terminals ----------
  type Mode = "board" | "tabs";
  const MODE_KEY = "raya.mode";
  function loadMode(): Mode {
    const m = localStorage.getItem(MODE_KEY);
    // Before the board was home there were three views: "lanes" is the board, the canvas is gone.
    return m === "tabs" ? "tabs" : "board";
  }
  let mode = $state<Mode>(loadMode());
  let boardProjectId = $state<string | null>(null);
  let editColumnsFor = $state<Project | null>(null);

  let selectedTask = $derived(tasks.find((tk) => tk.id === selectedTaskId) ?? null);
  /** The project in view when no task is selected: the last one a task or a terminal was picked
   *  in (deleting the selected task must not jump to another project's terminals). */
  let viewProjectId = $state<string | null>(null);
  let selectedProject = $derived(
    selectedTask
      ? (projects.find((p) => p.id === selectedTask.project_id) ?? null)
      : (projects.find((p) => p.id === viewProjectId) ?? projects[0] ?? null),
  );
  $effect(() => {
    if (selectedTask) viewProjectId = selectedTask.project_id;
  });
  /** The tabs view's strip: the selected project's terminals only. */
  let stripTabs = $derived(tabs.filter((tb) => tb.projectId === selectedProject?.id));
  // Picking a task of another project without a terminal of its own taking the screen (a task
  // just selected, a tab closed): the strip shows that project's tabs, on the one it was left on.
  // Also when one of its tabs appears while none is showing (a task started in the background).
  $effect(() => {
    const pid = selectedProject?.id;
    void stripTabs.length;
    if (mode !== "tabs" || !pid) return;
    untrack(() => {
      const active = tabs.find((tb) => tb.id === activeTabId);
      if (active?.projectId === pid) return;
      const mine = tabs.filter((tb) => tb.projectId === pid);
      const left = views[pid]?.active;
      const pick = mine.find((tb) => tb.taskId === selectedTaskId && tb.kind === "agent") ?? mine.find((tb) => tb.id === left) ?? mine.find((tb) => tb.taskId === selectedTaskId) ?? mine[0];
      if (pick) {
        setActive(pick.id);
        // The sidebar, the panel and the terminal on screen name the same task.
        if (pick.taskId && pick.taskId !== selectedTaskId) selectedTaskId = pick.taskId;
      } else if (active) {
        // Nothing of this project to show: the other project's tab keeps running, but it no
        // longer has the keyboard (a shortcut must not close a terminal nobody sees).
        views[active.projectId] = { active: activeTabId, pair };
        pair = null;
        activeTabId = null;
      }
    });
  });
  // Agents at work right now: an open terminal alone (idle, or waiting for you) is not one.
  let runningAgents = $derived(new Set(tabs.filter((tb) => tb.kind === "agent" && tb.alive && tb.taskId && statusOf(tb.taskId) === "working").map((tb) => tb.taskId)).size);
  let laneWaiting = $derived(tasks.filter((tk) => statuses[tk.id] === "waiting").length);
  let waitingCount = $derived(laneWaiting);
  let boardProject = $derived(projects.find((p) => p.id === boardProjectId) ?? selectedProject ?? projects[0] ?? null);
  /** The project in front of you: the board's, or the one whose terminals are open. */
  let hereProject = $derived(mode === "board" ? boardProject : selectedProject);
  /** With no project yet there is no board to show: the welcome screen takes its place. */
  let onBoard = $derived(mode === "board" && !!boardProject);
  /** The changes list is only kept fresh while something on screen shows it. */
  let changesShown = $derived(mode === "tabs" && panelOpen);
  let wslDistro = $derived(distros[0] ?? null);
  let totals = $derived(
    changes.reduce((acc, c) => ({ added: acc.added + (c.added ?? 0), removed: acc.removed + (c.removed ?? 0) }), {
      added: 0,
      removed: 0,
    }),
  );

  /** What the repositories of the selected task's folder have in common at the start of their
   *  names ("dna-mdb-Daily-Report-" in front of FE, WebApp…), up to a "-", "_" or ".": the
   *  changes panel shows only the part that tells them apart. Empty with a single repository. */
  let repoPrefix = $derived.by(() => {
    const dirs = (selectedTask?.repos?.length ? selectedTask.repos : selectedProject?.repos ?? []).map((r) => r.dir);
    if (dirs.length < 2) return "";
    let p = dirs[0];
    for (const d of dirs) while (!d.startsWith(p)) p = p.slice(0, -1);
    const end = Math.max(p.lastIndexOf("-"), p.lastIndexOf("_"), p.lastIndexOf("."));
    return end > 0 ? p.slice(0, end + 1) : "";
  });
  const repoLabel = (dir: string) => (repoPrefix && dir.startsWith(repoPrefix) && dir.length > repoPrefix.length ? dir.slice(repoPrefix.length) : dir);

  function say(text: string, bad = false) {
    toast = { text, bad, n: (toast?.n ?? 0) + 1 };
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = null), bad ? 9000 : 4000);
  }

  async function load() {
    const s = await api.getState();
    projects = s.projects;
    tasks = s.tasks;
    plans = s.plans ?? [];
    deals = s.deals ?? deals;
    statuses = s.statuses;
    distros = s.distros;
    links = s.links ?? [];
    handles = s.handles ?? {};
    linksPaused = !!s.links_paused;
    loadSettings(s.settings);
    updater.store = !!s.packaged;
    platform.os = s.platform ?? "windows";
  }

  function statusOf(taskId: string): Status {
    return statuses[taskId] ?? "idle";
  }

  function nextTermId() {
    termCounter += 1;
    return `term-${Date.now().toString(36)}-${termCounter}`;
  }

  function setMode(next: Mode) {
    if (next === mode) return;
    if (mode === "tabs" && pair) pairSide = pair[1] === activeTabId ? 1 : 0;
    if (next === "tabs" && pair) {
      // A tab picked in another view takes the half that had the keyboard.
      if (!activeTabId) activeTabId = pair[pairSide];
      else if (!pair.includes(activeTabId)) pair = pairSide === 0 ? [activeTabId, pair[1]] : [pair[0], activeTabId];
    }
    mode = next;
    try {
      localStorage.setItem(MODE_KEY, next);
    } catch {}
  }
  const switchMode = () => (mode === "tabs" ? showBoard(selectedProject) : setMode("tabs"));
  /** The project's board: where everything in it starts, and what its name leads back to. */
  function showBoard(project: Project | null) {
    if (project) boardProjectId = project.id;
    planScreen = null;
    setMode("board");
  }

  // ---------- Plans: a request becomes questions, then tasks, each with its agent ----------
  let plans = $state<Plan[]>([]);
  /** In the board's place: choosing the skill for what was written, or one plan. */
  let planScreen = $state<{ start: string | null; from?: string } | { plan: string; from?: string } | { deals: true; from?: string } | null>(null);
  /** What was agreed in the plans, and whether it still holds. */
  let deals = $state<Deals>({ list: [], asks: [], checking: [] });
  let onDeals = $derived(!!planScreen && "deals" in planScreen);
  const showDeals = () => (planScreen = { deals: true });
  let openPlan = $derived(planScreen && "plan" in planScreen ? (plans.find((p) => p.id === (planScreen as { plan: string }).plan) ?? null) : null);
  let starting = $derived(!!planScreen && "start" in planScreen);
  /** The task whose terminal gets the plan being written; none: the plan opens a terminal. */
  let startTask = $derived(planScreen && "start" in planScreen && planScreen.start ? (tasks.find((tk) => tk.id === (planScreen as { start: string }).start) ?? null) : null);
  /** The task on screen, as its terminal or as its plan: the switch beside its name. */
  let hereTask = $derived(mode === "tabs" ? selectedTask : (startTask ?? tasks.find((tk) => tk.id === (planScreen?.from ?? openPlan?.lead)) ?? null));
  /** What is being written to start a plan in each terminal. */
  let taskAsks = $state<Record<string, string>>({});
  const asked = (id?: string) => (id ? (taskAsks[id] ?? "") : boardText);
  function setAsk(id: string | undefined, text: string) {
    if (id) taskAsks[id] = text;
    else boardText = text;
  }
  const joined = (a: string, b: string) => (a.trim() ? `${a.trimEnd()} ${b}` : b);
  let leads = $derived(new Map(plans.map((p) => [p.lead, p])));
  /** The plan of the task in the terminals: the way back to it. */
  let taskPlan = $derived(selectedTask ? (plans.find((p) => p.lead === selectedTask!.id || p.tasks.some((x) => x.task_id === selectedTask!.id)) ?? null) : null);
  let herePlan = $derived(mode === "tabs" ? taskPlan : openPlan);
  const talkState = $derived({ phase: voice.phase, seconds: recorder.seconds, percent: voice.total ? Math.round((voice.got / voice.total) * 100) : 0 });

  function showPlan(p: Plan, from?: string) {
    boardProjectId = p.project_id;
    planScreen = { plan: p.id, from };
    setMode("board");
  }
  /** The other side of a terminal: its plan, or the place to ask for one. */
  function toPlan() {
    if (mode !== "tabs") return;
    if (taskPlan) return showPlan(taskPlan, selectedTask?.id);
    if (!selectedProject) return;
    boardProjectId = selectedProject.id;
    // A task without an agent cannot lead a plan: the plan gets a terminal of its own.
    const leads = selectedTask && !selectedTask.draft && selectedTask.agent !== "shell";
    planScreen = { start: leads ? selectedTask!.id : null, from: selectedTask?.id };
    setMode("board");
  }
  function toTerminal() {
    if (hereTask) openTask(hereTask);
  }
  /** A plan led by the agent of a terminal that is already there. */
  async function attachPlan(task: Task, skill: Plan["skill"]) {
    openTask(task, true);
    await follow(await api.planAttach(task.id, asked(task.id), skill, i18n.lang));
    delete taskAsks[task.id];
    const p = plans.find((x) => x.lead === task.id);
    if (p) showPlan(p);
  }
  /** Files for a plan's context, as its agents name them. */
  async function pickFiles(projectId: string): Promise<string[]> {
    const loc = projects.find((p) => p.id === projectId)?.location;
    if (isPreview) return ["/home/dev/shop-web/docs/cupons.md"];
    const got = await openDialog({ multiple: true, title: t("note.attach") }).catch(() => null);
    return loc && got ? (Array.isArray(got) ? got : [got]).map((p) => insidePath(p, loc)) : [];
  }
  /** One of the user's own skills, in a terminal that is already there: the message is left in it. */
  function askThere(task: Task, text: string) {
    delete taskAsks[task.id];
    openTask(task);
    const tab = tabs.find((tb) => tb.kind === "agent" && tb.taskId === task.id && tb.alive);
    if (tab) window.dispatchEvent(new CustomEvent("raya:paste", { detail: { id: tab.id, text } }));
  }
  /** A task picked anywhere: the plan it leads, while there is something to see there, or its
   *  terminal. */
  function openCard(task: Task) {
    const p = leads.get(task.id);
    if (p && (p.skill === "mergulho" || p.phase !== "running" || waitsUser(p) || delivered(p))) showPlan(p);
    else openTask(task);
  }
  /** Runs a decision on a plan and follows it: new cards, and the tasks that start now. */
  async function decide(run: () => Promise<PlanStep>, wake: string[] = []): Promise<boolean> {
    // What was decided is typed into these terminals: the agent has to be there.
    for (const id of wake) {
      const tk = tasks.find((x) => x.id === id);
      if (tk) openTask(tk, true);
    }
    try {
      await follow(await run());
      return true;
    } catch (e) {
      say(errorText(e), true);
      return false;
    }
  }
  /** A decision about something agreed: whoever has to hear it has its terminal open. */
  async function settle(run: () => Promise<Deals>, wake?: string | null): Promise<boolean> {
    const tk = wake && tasks.find((x) => x.id === wake);
    if (tk) openTask(tk, true);
    try {
      deals = await run();
      return true;
    } catch (e) {
      say(errorText(e), true);
      return false;
    }
  }
  async function follow(s: PlanStep) {
    plans = s.plans;
    s.tasks.forEach(replaceTask);
    tasks = tasks.filter((tk) => !s.gone.includes(tk.id));
    for (const id of s.start) {
      const tk = tasks.find((x) => x.id === id);
      const p = projects.find((x) => x.id === tk?.project_id);
      if (tk && p) startWaiting(tk, p, true);
    }
  }
  async function newPlan(project: Project, skill: Plan["skill"], agent: Task["agent"]) {
    const s = await api.planCreate({
      projectId: project.id,
      ask: boardText,
      skill,
      agent,
      lang: i18n.lang,
      inProject: localStorage.getItem(`raya.where.${project.id}`) === "here",
      installDeps: settings.install_deps,
    });
    await follow(s);
    boardText = "";
    const lead = s.tasks[0]?.id;
    const tk = tasks.find((x) => x.id === lead);
    const p = plans.find((x) => x.lead === lead);
    if (tk) openTask(tk, true);
    if (p) showPlan(p);
  }

  /** A project without git that has become a repository: it gets git from now on. */
  const refreshingGit = new Set<string>();
  function refreshGit(p: Project) {
    if (isPreview || refreshingGit.has(p.id)) return;
    refreshingGit.add(p.id);
    api
      .projectRefreshGit(p.id)
      .then((r) => {
        if (!r) return;
        const i = projects.findIndex((x) => x.id === r.project.id);
        if (i >= 0) projects[i] = r.project;
        r.tasks.forEach(replaceTask);
      })
      .catch(() => {})
      .finally(() => refreshingGit.delete(p.id));
  }

  // ---------- The base branch: what each task is missing, and tasks that wait for another ----------
  // Asked on window focus, when an agent stops and after a merge: never on a timer.
  let behind = $state<Record<string, number>>({});
  const checkingBase = new Set<string>();
  /** A forced check asked while one was running: it runs once more when that one ends. */
  const baseAgain = new Set<string>();
  const baseCheckedAt = new Map<string, number>();
  function checkBase(p: Project | null | undefined, force = false) {
    if (!p || !hasGit(p)) return;
    if (checkingBase.has(p.id)) {
      if (force) baseAgain.add(p.id);
      return;
    }
    if (!tasks.some((tk) => tk.project_id === p.id && (!tk.draft || tk.after)) && !deals.list.some((x) => x.project_id === p.id)) return;
    if (!force && Date.now() - (baseCheckedAt.get(p.id) ?? 0) < 5000) return;
    baseCheckedAt.set(p.id, Date.now());
    checkingBase.add(p.id);
    api
      .baseStatus(p.id)
      .then((r) => {
        const next: Record<string, number> = {};
        for (const [id, n] of Object.entries(behind)) if (tasks.find((tk) => tk.id === id)?.project_id !== p.id) next[id] = n;
        behind = { ...next, ...r.behind };
        for (const id of r.told) {
          const tk = tasks.find((x) => x.id === id);
          if (tk) {
            tk.after = null;
            say(t("base.told", { task: taskName(tk), base: p.base_branch }));
          }
        }
        for (const id of r.stopped ?? []) {
          const tk = tasks.find((x) => x.id === id);
          if (tk) tk.after = null;
        }
        for (const id of r.ready) {
          const tk = tasks.find((x) => x.id === id);
          if (tk) startWaiting(tk, p);
        }
      })
      .catch(() => {})
      .finally(() => {
        checkingBase.delete(p.id);
        if (baseAgain.delete(p.id)) checkBase(p, true);
      });
  }
  /** A card that waited for another task starts now, without taking the screen. */
  async function startWaiting(task: Task, p: Project, quiet = false) {
    if (startingIds.has(task.id)) return;
    startingIds.add(task.id);
    try {
      const started = replaceTask(await api.startTask(task.id, { branch: null, existing_branch: false, install_deps: settings.install_deps, in_project: false }));
      openTask(started, true);
      if (!quiet) say(t("base.started", { task: taskName(started), base: p.base_branch }));
    } catch (e) {
      // Not again on every focus: the card stops waiting and stays in Backlog to start by hand.
      say(errorText(e), true);
      api.stopWaiting(task.id).then(replaceTask, () => {});
    } finally {
      startingIds.delete(task.id);
    }
  }
  let syncing = $state("");
  async function syncBase(task: Task, ask: boolean) {
    const base = baseName(projects.find((p) => p.id === task.project_id), t("base.word"));
    syncing = task.id;
    try {
      if (ask) {
        await api.askSync(task.id);
        say(t("base.asked"));
        return;
      }
      const out = await api.syncBase(task.id);
      if (out === "merged") {
        say(t("base.merged", { base }));
        delete behind[task.id];
        refreshChanges();
      } else say(t(out === "conflict" ? "base.conflict" : "base.dirty", { base }), true);
    } catch (e) {
      say(errorText(e), true);
    } finally {
      syncing = "";
    }
  }
  async function stopWaiting(task: Task) {
    try {
      replaceTask(await api.stopWaiting(task.id));
    } catch (e) {
      say(errorText(e), true);
    }
  }

  // ---------- Board ----------
  function replaceTask(next: Task) {
    const i = tasks.findIndex((tk) => tk.id === next.id);
    if (i >= 0) tasks[i] = next;
    else tasks.push(next);
    return tasks.find((tk) => tk.id === next.id)!;
  }
  function openFromBoard(task: Task) {
    boardProjectId = task.project_id;
    openCard(task);
  }
  async function moveCard(task: Task, columnId: string) {
    const before = { column: task.column, column_since: task.column_since, pinned: task.pinned };
    task.column = columnId;
    task.column_since = Math.floor(Date.now() / 1000);
    task.pinned = true;
    try {
      await api.moveTask(task.id, columnId);
    } catch (e) {
      Object.assign(task, before);
      say(errorText(e), true);
    }
  }
  const startingIds = new Set<string>();
  async function startNow(task: Task) {
    if (startingIds.has(task.id)) return;
    startingIds.add(task.id);
    try {
      // Started from the board: where it works follows the last choice made for this project,
      // unless the card was saved with a branch of its own.
      const inProject = !task.draft?.branch && localStorage.getItem(`raya.where.${task.project_id}`) === "here";
      const started = replaceTask(await api.startTask(task.id, { branch: null, existing_branch: false, install_deps: settings.install_deps, in_project: inProject }));
      openFromBoard(started);
    } catch (e) {
      say(errorText(e), true);
    } finally {
      startingIds.delete(task.id);
    }
  }
  async function saveColumns(project: Project, columns: Column[]) {
    await api.setColumns(project.id, columns);
    await load();
  }
  function prRefresh() {
    if (mode === "board" && hasGit(boardProject) && !isPreview) api.prStatus(boardProject.id).catch(() => {});
  }
  $effect(() => {
    void boardProject?.id;
    if (mode === "board") prRefresh();
  });
  function boxStyle(id: string): string {
    // Tabs split in two: each half takes its side of the divider (a 1 px line between them).
    if (mode === "tabs" && pair) {
      const p = +(splitRatio * 100).toFixed(3);
      if (id === pair[0]) return `width:calc(${p}% - 0.5px)`;
      if (id === pair[1]) return `left:calc(${p}% + 0.5px);width:calc(${100 - p}% - 0.5px)`;
    }
    return "";
  }

  // ---------- Tasks and tabs ----------
  /** `background`: the terminal starts (and its agent runs) without taking the screen. */
  function openTask(task: Task, background = false) {
    // A jotted-down task has no terminal yet: opening it means starting it.
    if (task.draft) return newTask(projects.find((p) => p.id === task.project_id) ?? null, "start", task);
    if (!background) {
      selectedTaskId = task.id;
      setMode("tabs");
    }
    const existing = tabs.find((tb) => tb.kind === "agent" && tb.taskId === task.id && tb.alive);
    if (existing) {
      if (background) return;
      setActive(existing.id);
      return;
    }
    const id = nextTermId();
    tabs.push({
      id,
      kind: "agent",
      taskId: task.id,
      projectId: task.project_id,
      title: taskName(task),
      alive: true,
      start: async (cols, rows, ch) => {
        await api.openTaskTerminal(task.id, id, cols, rows, ch);
        task.started = true;
      },
    });
    if (background) return;
    setActive(id);
  }

  /** `beside`: the new terminal opens in the right half of a split, next to the active tab. */
  function openShell(beside = false) {
    const project = selectedProject;
    if (!project) {
      addingProject = true;
      return;
    }
    const taskId = selectedTask && selectedTask.project_id === project.id ? selectedTask.id : null;
    const id = nextTermId();
    // Named after the task it opens in (its folder), or the project.
    const owner = taskId ? taskName(selectedTask) : project.name;
    tabs.push({
      id,
      kind: "shell",
      taskId,
      projectId: project.id,
      title: `${owner} · ${t("tabs.terminal")}`,
      alive: true,
      start: (cols, rows, ch) => api.openShell(project.id, taskId, id, cols, rows, ch),
    });
    if (beside && activeTabId && mode === "tabs") {
      pair = [activeTabId, id];
      activeTabId = id;
    } else setActive(id);
  }

  /** A plain terminal, from anywhere: on the board, in that project's own folder. */
  function newShell() {
    if (mode === "board" && boardProject) {
      selectedTaskId = null;
      viewProjectId = boardProject.id;
      setMode("tabs");
    }
    openShell();
  }

  function selectTab(tab: Tab) {
    setMode("tabs");
    setActive(tab.id);
    if (tab.taskId) selectedTaskId = tab.taskId;
    else if (selectedProject?.id !== tab.projectId) {
      // A project's own terminal (no task): that project comes into view.
      selectedTaskId = null;
      viewProjectId = tab.projectId;
    }
    // Something run in another terminal of the same task may have changed its files.
    if (changesShown) refreshChanges();
    focusTick++;
  }

  /** Splits the tabs view with the next tab (a new terminal when there is none), or unsplits it.
   *  Unsplitting keeps the half that has the keyboard; the other tab keeps running behind it. */
  function toggleSplit() {
    if (mode !== "tabs" || !activeTabId) return;
    focusActiveSoon();
    if (pair) {
      pair = null;
      return;
    }
    const i = stripTabs.findIndex((tb) => tb.id === activeTabId);
    if (i < 0) return;
    // The halves follow the tab strip's order: the earlier tab goes on the left.
    if (stripTabs[i + 1]) pair = [stripTabs[i].id, stripTabs[i + 1].id];
    else if (stripTabs[i - 1]) pair = [stripTabs[i - 1].id, stripTabs[i].id];
    else openShell(true);
  }

  /** After the split button, the keyboard goes back to the terminal that has it. */
  function focusActiveSoon() {
    requestAnimationFrame(() => {
      const ta = document.querySelector<HTMLTextAreaElement>(`.pane[data-tab="${activeTabId}"] .xterm-helper-textarea`);
      if (ta && document.activeElement !== ta) ta.focus();
    });
  }

  /** A click or focus inside one half gives it the keyboard (and its task the side panel). */
  function focusHalf(tab: Tab) {
    if (mode !== "tabs" || !pair?.includes(tab.id) || activeTabId === tab.id) return;
    activeTabId = tab.id;
    if (tab.taskId) selectedTaskId = tab.taskId;
  }

  // ---------- The sidebar's width ----------
  // Dragged at its right edge (long project names), kept between runs.
  const SIDE_W_KEY = "raya.sideW";
  const SIDE_W = 272;
  const clampSide = (w: number) => (Number.isFinite(w) ? Math.round(Math.min(Math.min(520, innerWidth * 0.5), Math.max(220, w))) : SIDE_W);
  let sideW = $state(clampSide(Number(localStorage.getItem(SIDE_W_KEY)) || SIDE_W));
  let sideResizing = $state(false);
  function saveSideW() {
    try {
      localStorage.setItem(SIDE_W_KEY, String(sideW));
    } catch {}
  }
  function startSideDrag(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    sideResizing = true;
    const move = (ev: PointerEvent) => (sideW = clampSide(ev.clientX));
    const up = () => {
      sideResizing = false;
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      removeEventListener("pointercancel", up);
      removeEventListener("blur", up);
      saveSideW();
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
    addEventListener("pointercancel", up);
    addEventListener("blur", up);
  }
  function resetSideW() {
    sideW = SIDE_W;
    saveSideW();
  }
  function sideKey(e: KeyboardEvent) {
    const step = e.key === "ArrowLeft" ? -16 : e.key === "ArrowRight" ? 16 : 0;
    if (!step) return;
    e.preventDefault();
    sideW = clampSide(sideW + step);
    saveSideW();
  }

  function startSplitDrag(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    const stage = (e.currentTarget as HTMLElement).closest(".stage") as HTMLElement;
    const r = stage.getBoundingClientRect();
    splitDragging = true;
    // On the window, not the divider: the divider can go away mid-drag (a shortcut unsplits),
    // and the drag must still end.
    const move = (ev: PointerEvent) => (splitRatio = clampRatio((ev.clientX - r.left) / r.width, r.width));
    const up = () => {
      splitDragging = false;
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      removeEventListener("pointercancel", up);
      removeEventListener("blur", up);
      try {
        localStorage.setItem(SPLIT_KEY, String(splitRatio));
      } catch {}
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
    addEventListener("pointercancel", up);
    addEventListener("blur", up);
  }
  function resetSplit() {
    splitRatio = 0.5;
    try {
      localStorage.setItem(SPLIT_KEY, "0.5");
    } catch {}
  }
  function splitKey(e: KeyboardEvent) {
    const step = e.key === "ArrowLeft" ? -0.05 : e.key === "ArrowRight" ? 0.05 : 0;
    if (!step) return;
    e.preventDefault();
    const w = (e.currentTarget as HTMLElement).closest(".stage")?.clientWidth ?? 0;
    splitRatio = clampRatio(splitRatio + step, w);
    try {
      localStorage.setItem(SPLIT_KEY, String(splitRatio));
    } catch {}
  }

  function closeTab(id: string) {
    const i = tabs.findIndex((tb) => tb.id === id);
    if (i < 0) return;
    const pid = tabs[i].projectId;
    tabs.splice(i, 1);
    // Closing one half of the split gives the whole view to the other half.
    let other: string | null = null;
    if (pair?.includes(id)) {
      other = pair[0] === id ? pair[1] : pair[0];
      pair = null;
    }
    if (activeTabId === id) {
      // The next tab of the same project: the strip does not jump to another project.
      const near = tabs.slice(i).find((tb) => tb.projectId === pid) ?? tabs.slice(0, i).reverse().find((tb) => tb.projectId === pid);
      const next = (other && tabs.find((tb) => tb.id === other)) || near;
      // On the board no other terminal takes the keyboard behind it.
      if (mode === "board") activeTabId = null;
      else {
        activeTabId = next?.id ?? null;
        if (next?.taskId) selectedTaskId = next.taskId;
      }
    }
  }

  async function removeTask(task: Task) {
    const project = projects.find((p) => p.id === task.project_id);
    // A jotted-down task has no worktree or branch yet, like a task in a plain folder; a task
    // right in the project folder has none of its own: deleting it touches nothing on disk.
    const copies = task.repos?.length && !task.draft && !task.in_project ? listOf(task.repos.map((r) => r.dir)) : "";
    const plain = !copies && ((!!project && !hasGit(project)) || !!task.draft || task.in_project);
    const ok = await ask(
      plain
        ? t("ask.deleteTaskPlain", { title: taskName(task) })
        : copies
          ? t("ask.deleteTaskMulti", { title: taskName(task), list: copies, branch: task.branch })
          : t("ask.deleteTask", { title: taskName(task), branch: task.branch }),
      { title: t("side.deleteTask"), kind: "warning", okLabel: t("ask.delete"), cancelLabel: t("ask.cancel") },
    );
    if (!ok) return;
    for (const tb of tabs.filter((tb) => tb.taskId === task.id)) closeTab(tb.id);
    try {
      await api.deleteTask(task.id);
      tasks = tasks.filter((tk) => tk.id !== task.id);
      delete statuses[task.id];
      if (selectedTaskId === task.id) selectedTaskId = null;
      say(plain ? t("msg.taskDeletedPlain") : t("msg.taskDeleted"));
    } catch (e) {
      say(errorText(e), true);
    }
  }

  async function removeProject(project: Project) {
    const count = tasks.filter((tk) => tk.project_id === project.id).length;
    const ok = await ask(
      count ? t("ask.removeProjectTasks", { name: project.name, n: count }) : t("ask.removeProject", { name: project.name }),
      { title: t("side.removeProject"), kind: "warning", okLabel: t("ask.remove"), cancelLabel: t("ask.cancel") },
    );
    if (!ok) return;
    for (const tb of tabs.filter((tb) => tb.projectId === project.id)) closeTab(tb.id);
    try {
      await api.removeProject(project.id);
      projects = projects.filter((p) => p.id !== project.id);
      plans = plans.filter((p) => p.project_id !== project.id);
      if (selectedTask?.project_id === project.id) selectedTaskId = null;
      tasks = tasks.filter((tk) => tk.project_id !== project.id);
      say(t("msg.projectRemoved", { name: project.name }));
    } catch (e) {
      say(errorText(e), true);
    }
  }

  /** The task the list on screen belongs to, and the latest request (an older answer that
   *  arrives late is dropped). */
  let changesFor: string | null = null;
  let changesSeq = 0;
  async function refreshChanges() {
    const id = selectedTaskId;
    const seq = ++changesSeq;
    if (!id) {
      changes = [];
      changesFor = null;
      return;
    }
    try {
      const look = await api.taskChanges(id);
      if (id === selectedTaskId && seq === changesSeq) {
        changes = look.files;
        changesFor = id;
        changesError = look.failed ? errorText(look.failed) : "";
      }
    } catch (e) {
      if (id === selectedTaskId && seq === changesSeq) changesError = errorText(e);
    }
  }
  /** A command was run in a terminal of the selected task: its files may have changed. Looked
   *  at once it has had a moment to finish (one look per burst of commands). */
  let submitTimer: ReturnType<typeof setTimeout> | undefined;
  function ranCommand(tab: Tab) {
    if (tab.kind !== "shell" || !tab.taskId || tab.taskId !== selectedTaskId) return;
    clearTimeout(submitTimer);
    submitTimer = setTimeout(() => {
      if (changesShown && !document.hidden) refreshChanges();
    }, 2500);
  }

  /** Merge and PR act on the task they were asked for, whatever is selected when they end. */
  function mergeTask(task: Task, project: Project | null) {
    const multi = !!task.repos?.length;
    return action(
      "merge",
      () => api.taskMerge(task.id).then((out) => (multi ? t("panel.mergedRepos", { list: listOf(out.split("\n")) }) : out)),
      multi ? undefined : t("panel.merged", { b: project?.base_branch ?? "main" }),
    ).then(() => checkBase(project, true));
  }
  function prTask(task: Task, project: Project | null) {
    const multi = isMulti(project) || !!task.repos?.length;
    return action("pr", () =>
      api.taskPr(task.id).then((out) => {
        // Azure DevOps without `az`: the browser gets the page to create it, filled in.
        const lines = out.trim().split("\n").map((l) => ({ repo: l.split("\t")[0], url: l.split("\t").at(-1)!.trim() }));
        const byHand = lines.filter((l) => l.url.includes("/pullrequestcreate?"));
        for (const l of byHand) api.openUrl(l.url).catch((e) => say(errorText(e), true));
        if (!multi) return byHand.length ? t("panel.prBrowser") : out;
        const repos = lines.filter((l) => !byHand.includes(l)).map((l) => l.repo);
        const said = repos.length ? t(repos.length === 1 ? "panel.prOpened1" : "panel.prsOpened", { list: listOf(repos) }) : "";
        return byHand.length ? `${said} ${t("panel.prBrowserIn", { list: listOf(byHand.map((l) => l.repo)) })}`.trim() : said;
      }),
    );
  }

  async function action(name: string, fn: () => Promise<string | void>, okText?: string) {
    busyAction = name;
    try {
      const out = await fn();
      say(okText ?? (typeof out === "string" && out.trim() ? out.trim().split("\n").slice(-1)[0] : t("msg.done")));
      refreshChanges();
    } catch (e) {
      say(errorText(e), true);
    } finally {
      busyAction = "";
    }
  }

  /** The task's folder in VS Code or in the system's file manager. */
  function openIn(where: "code" | "folder", task: Task) {
    return action(
      where,
      async () => {
        try {
          await (where === "code" ? api.openVscode(task.id) : api.openFolder(task.id));
        } catch (e) {
          const code = errorText(e).trim();
          throw code === "VSCODE_MISSING" ? t("panel.vscodeMissing") : code === "FOLDER_GONE" ? t("panel.folderGone") : e;
        }
      },
      where === "code" ? t("panel.vscodeOk") : t("panel.folderOk"),
    );
  }

  /** The task's diff, opened at `file` when one was clicked. */
  async function showDiff(file?: FileChange) {
    if (!selectedTask) return;
    const task = selectedTask;
    try {
      diffView = { title: t("diff.title", { title: taskName(task) }), diff: await (file?.kind === "new" ? api.newFileDiff(task.id, file) : api.taskDiff(task.id)), file };
    } catch (e) {
      say(errorText(e), true);
    }
  }

  const isLead = (taskId: string | null) => !!taskId && links.some((l) => l.from === taskId);
  const isLinked = (taskId: string | null) => !!taskId && links.some((l) => l.from === taskId || l.to === taskId);
  const at = (taskId: string) => `@${handles[taskId] ?? "?"}`;
  /** The task whose links to other agents are open. */
  let linksOf = $state<Task | null>(null);
  async function toggleLink(from: Task, to: Task) {
    const old = links.find((l) => l.from === from.id && l.to === to.id);
    try {
      if (old) {
        await api.linkRemove(old.id);
        links = links.filter((l) => l.id !== old.id);
        return;
      }
      const p = await api.linkCreate(from.id, to.id);
      links = p.links;
      handles = p.handles;
    } catch (err) {
      say(errorText(err), true);
    }
  }

  async function togglePauseLinks() {
    const next = !linksPaused;
    try {
      await api.linksPause(next);
      linksPaused = next;
      say(next ? t("link.paused") : t("link.resumed"));
    } catch (err) {
      say(errorText(err), true);
    }
  }


  let paletteItems = $derived.by<PaletteItem[]>(() => {
    const items: PaletteItem[] = [];
    for (const task of tasks) {
      const project = projects.find((p) => p.id === task.project_id);
      const st = statusOf(task.id);
      items.push({
        id: `task-${task.id}`,
        group: t("pal.tasks"),
        label: taskName(task),
        hint: `${project?.name ?? ""} · ${agentLabel[task.agent]} · ${task.draft ? t("raias.notStarted") : t(`status.${st}`)}`,
        dot: st,
        run: () => openCard(task),
      });
    }
    const act = (id: string, label: string, run: () => void, kbd?: string) =>
      items.push({ id: `act-${id}`, group: t("pal.actions"), label, kbd, run });
    act("new-task", t("side.newTask"), () => newTask(hereProject), "Ctrl+Shift+N");
    act("terminal", t("pal.newTerminal"), newShell, "Ctrl+Shift+T");
    if (mode === "tabs") act("note", t("pal.newNote"), () => openNote(), "Ctrl+Shift+M");
    act("add-project", t("side.addProject"), () => (addingProject = true));
    act("where", mode === "tabs" ? t("pal.toBoard") : t("pal.toTerminals"), switchMode, "Ctrl+Shift+L");
    if (hereProject && deals.list.some((x) => x.project_id === hereProject.id))
      act("deals", t("deals.title"), () => {
        showBoard(hereProject);
        showDeals();
      });
    if (mode === "board") {
      act("draft", t("raias.addDraft"), () => newTask(boardProject, "draft"));
      if (boardProject) act("columns", t("raias.editColumns"), () => (editColumnsFor = boardProject));
    } else {
      act("panel", panelOpen ? t("panel.hide") : t("panel.show"), togglePanel, "Ctrl+Shift+J");
    }
    if (mode === "board" && openPlan && !sideNeeded(openPlan)) act("notes", notesOpen ? t("plan.hideSide") : t("plan.showSide"), () => toggleNotes(), "Ctrl+Shift+J");
    act("sidebar", sideOpen ? t("side.hide") : t("side.show"), toggleSide, "Ctrl+Shift+B");
    if (mode === "tabs" && activeTabId) act("split", pair ? t("tabs.unsplit") : t("tabs.split"), toggleSplit, "Ctrl+Shift+D");
    act("settings", t("side.settings"), () => (showSettings = true), "Ctrl+,");
    act("updates", t("pal.checkUpdates"), () => {
      showSettings = true;
      checkForUpdate(false);
    });
    for (const project of projects) {
      items.push({
        id: `proj-${project.id}`,
        group: t("pal.projects"),
        label: t("pal.newTaskIn", { name: project.name }),
        hint: locationLabel(project.location),
        run: () => newTask(project),
      });
    }
    return items;
  });

  function onKey(e: KeyboardEvent) {
    const inTerminal = !!(e.target as HTMLElement | null)?.closest?.(".xterm");
    // The page loading again would end every terminal: F5 and Ctrl+R do nothing here (inside
    // a terminal they go to the shell as usual).
    if (!isPreview && !inTerminal && (e.key === "F5" || (e.ctrlKey && !e.altKey && e.key.toLowerCase() === "r"))) {
      e.preventDefault();
      return;
    }
    // A dialog or the palette is open: the shortcuts do not act on what is behind it (closing a
    // terminal there would end its agent). Only the palette's own shortcut closes it.
    if (document.querySelector('.backdrop [role="dialog"]')) {
      if (showPalette && e.ctrlKey && e.key.toLowerCase() === "k") {
        showPalette = false;
        e.preventDefault();
        e.stopPropagation();
      }
      return;
    }
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "k") {
      // Inside a terminal Ctrl+K belongs to the shell (kill-line); Ctrl+Shift+K works everywhere.
      if ((e.target as HTMLElement | null)?.closest?.(".xterm")) return;
      showPalette = !showPalette;
    } else if (e.ctrlKey && !e.shiftKey && e.key === ",") {
      showSettings = true;
    } else if (e.ctrlKey && e.shiftKey) {
      const k = e.key.toLowerCase();
      if (k === "n") {
        if (!newTaskFor) newTask(hereProject);
      } else if (k === "t") {
        newShell();
      } else if (k === "m") {
        if (mode === "tabs") openNote();
      } else if (k === "w" && activeTabId && mode === "tabs") closeTab(activeTabId);
      else if (k === "d" && mode === "tabs") toggleSplit();
      else if (k === " " && !e.repeat) toggleVoice();
      else if (k === "l") switchMode();
      else if (k === "k") showPalette = !showPalette;
      else if (k === "b") toggleSide();
      else if (k === "j" && mode === "tabs") togglePanel();
      else if (k === "j" && openPlan && !sideNeeded(openPlan)) toggleNotes();
      else return;
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }

  onMount(() => {
    initUpdater();
    // Raya hit an internal error last time: say so, with where the details are.
    if (!isPreview) api.crashReport().then((r) => r && say(t("crash.last", { e: r }), true)).catch(() => {});
    load()
      .then(() => {
        projects.filter(hasGit).forEach((p) => checkBase(p, true));
        reopenNotes();
        if (!isPreview || !tasks[0]) return;
        const view = new URLSearchParams(location.search).get("view");
        if (view === "welcome") return setMode("tabs");
        if (view?.startsWith("raias")) {
          setMode("board");
          if (view === "raias-cols") editColumnsFor = projects[0];
          if (view === "raias-draft") newTask(projects[0], "draft");
          if (view === "raias-new") newTask(projects[0], "new");
          return;
        }
        if (view === "start") {
          boardText = tasks[0].prompt;
          setMode("board");
          return (planScreen = { start: null });
        }
        if (view === "deals") {
          setMode("board");
          return showDeals();
        }
        if (view?.startsWith("plan") && plans[0]) return showPlan(plans[0]);
        if (view === "multi-new") return newTask(projects[0]);
        openTask(tasks[0]);
        if (view === "split" && tasks[1]) {
          openTask(tasks[1], true);
          // After the sample output is written, as a real split happens on terminals already running.
          setTimeout(toggleSplit, 300);
        }
      })
      .catch((e) => say(errorText(e), true));
    const un: Array<() => void> = [];
    listen<{ task_id: string; status: Status }>("task-status", (ev) => {
      const was = statuses[ev.payload.task_id];
      if (sideFilter !== "all" && was && (sideFilter === "active" ? isActive(was) && !isActive(ev.payload.status) : was === "waiting" && ev.payload.status !== "waiting"))
        linger(ev.payload.task_id);
      statuses[ev.payload.task_id] = ev.payload.status;
      // An agent in a folder without git may have just made it a repository.
      if (ev.payload.status !== "working") {
        const tk = tasks.find((x) => x.id === ev.payload.task_id);
        const p = tk && projects.find((x) => x.id === tk.project_id);
        if (p && !p.git) refreshGit(p);
        // A finished turn may have merged something: not on every "waiting".
        if (p && hasGit(p) && ev.payload.status === "done") checkBase(p, true);
      }
      if (ev.payload.task_id === selectedTaskId && changesShown) refreshChanges();
    }).then((u) => un.push(u));
    listen<{ task_id: string; column: string; column_since: number; pinned: boolean }>("task-column", (ev) => {
      const tk = tasks.find((x) => x.id === ev.payload.task_id);
      if (!tk) return;
      tk.column = ev.payload.column;
      tk.column_since = ev.payload.column_since;
      tk.pinned = ev.payload.pinned;
      const col = projects.find((p) => p.id === tk.project_id)?.board?.columns.find((c) => c.id === tk.column);
      if (col?.rule === "done") prRefresh();
    }).then((u) => un.push(u));
    listen<{ task_id: string; pr: Task["pr"] }>("task-pr", (ev) => {
      const tk = tasks.find((x) => x.id === ev.payload.task_id);
      if (tk) tk.pr = ev.payload.pr;
    }).then((u) => un.push(u));
    listen<string>("agent-ended", (ev) => {
      const tk = tasks.find((x) => x.id === ev.payload);
      if (tk) say(t("agent.ended", { name: taskName(tk) }), true);
    }).then((u) => un.push(u));
    listen<Plan[]>("plans-changed", (ev) => {
      // The agent gave the plan a short name: its card carries it.
      for (const p of ev.payload) {
        const tk = tasks.find((x) => x.id === p.lead);
        if (tk && p.title !== leads.get(p.lead)?.title) tk.title = p.title;
      }
      plans = ev.payload;
    }).then((u) => un.push(u));
    listen<Deals>("deals-changed", (ev) => {
      deals = ev.payload;
    }).then((u) => un.push(u));
    listen<string[]>("deals-broke", (ev) => {
      const list = deals.list.filter((x) => ev.payload.includes(x.id));
      if (list.length > 1) return say(t("deals.toastN", { n: list.length }), true);
      if (list[0]) say(t(who(list[0]) ? "deals.toast" : "deals.toastAlone", { who: who(list[0]), text: list[0].text }), true);
    }).then((u) => un.push(u));
    listen<{ links: LinkView[]; handles: Record<string, string> }>("links-changed", (ev) => {
      links = ev.payload.links;
      handles = ev.payload.handles;
    }).then((u) => un.push(u));
    listen<{ id: string; code: number | null }>("pty-exit", (ev) => {
      const tab = tabs.find((tb) => tb.id === ev.payload.id);
      if (tab) tab.alive = false;
    }).then((u) => un.push(u));

    // Nothing is polled while the window is hidden, and changes only while a panel shows them.
    const tickMem = () => {
      if (document.hidden) return;
      api
        .memoryMb()
        .then((m) => (memory = m))
        .catch(() => {});
    };
    tickMem();
    const memTimer = setInterval(tickMem, 5000);
    // Claude's plan usage: a small local file, read twice a minute while the window shows.
    const tickUsage = () => {
      if (document.hidden) return;
      if (!settings.claude_usage) {
        claudeUsage = null;
        return;
      }
      api
        .claudeUsage()
        .then((u) => (claudeUsage = u))
        .catch(() => {});
    };
    tickUsage();
    const usageTimer = setInterval(tickUsage, 30000);
    window.addEventListener("focus", tickUsage);
    un.push(() => {
      clearInterval(usageTimer);
      window.removeEventListener("focus", tickUsage);
    });
    const onFocus = () => {
      projects.filter((p) => !p.git).forEach(refreshGit);
      projects.filter(hasGit).forEach((p) => checkBase(p));
      if (changesShown) refreshChanges();
    };
    window.addEventListener("focus", onFocus);
    un.push(() => window.removeEventListener("focus", onFocus));
    // The webview's own right-click menu offers "Refresh", which would end every terminal. It
    // stays where it is useful: text fields, terminals (copy and paste) and selected text.
    const onMenu = (e: MouseEvent) => {
      const el = e.target as HTMLElement | null;
      if (isPreview || el?.closest?.("input, textarea, [contenteditable], .xterm") || getSelection()?.toString()) return;
      e.preventDefault();
    };
    window.addEventListener("contextmenu", onMenu);
    un.push(() => window.removeEventListener("contextmenu", onMenu));
    // Files dropped on a terminal: their paths are typed in, as that terminal's shell names
    // them (inside WSL, C:\x is /mnt/c/x).
    if (!isPreview) {
      getCurrentWebview()
        .onDragDropEvent((ev) => {
          if (ev.payload.type !== "drop" || document.querySelector('.backdrop [role="dialog"]')) return;
          const { paths, position } = ev.payload;
          const el = document.elementFromPoint(position.x / devicePixelRatio, position.y / devicePixelRatio);
          const field = el?.closest?.("[data-drop-files]");
          if (field && openPlan) {
            const loc = projects.find((p) => p.id === openPlan!.project_id)?.location;
            if (loc) field.dispatchEvent(new CustomEvent("raya:files", { detail: paths.map((p) => insidePath(p, loc)) }));
            return;
          }
          const id = el?.closest?.(".pane")?.getAttribute("data-tab");
          const tab = tabs.find((tb) => tb.id === id);
          const project = projects.find((p) => p.id === tab?.projectId);
          if (!tab || !project || !paths.length) return;
          const text = paths.map((p) => shellPath(p, project.location)).join(" ") + " ";
          window.dispatchEvent(new CustomEvent("raya:paste", { detail: { id: tab.id, text } }));
        })
        .then((u) => un.push(u))
        .catch(() => {});
    }
    // The changes list follows events: the task picked, the panel opened, the window focused,
    // the agent stopping, an action done. Only while the agent works does it also look every
    // 15 s (each look is a git run, a wsl.exe on WSL).
    const changesTimer = setInterval(() => {
      if (!document.hidden && changesShown && selectedTaskId && statuses[selectedTaskId] === "working") refreshChanges();
    }, 15000);
    return () => {
      un.forEach((u) => u());
      clearInterval(memTimer);
      clearInterval(changesTimer);
    };
  });

  $effect(() => {
    // Another task: its list starts empty. The same task (the panel opening again) keeps what
    // it had until the new answer comes.
    if (changesFor !== selectedTaskId) {
      changes = [];
      changesFor = null;
    }
    changesError = "";
    if (changesShown) refreshChanges();
  });

  // The keyboard goes back to the terminal when a dialog or the palette closes.
  let focusTick = $state(0);
  let overlayWas = false;
  $effect(() => {
    const open = showPalette || showSettings || addingProject || !!newTaskFor || !!diffView || !!linksOf;
    if (overlayWas && !open) untrack(() => focusTick++);
    overlayWas = open;
  });
</script>

<svelte:window onkeydowncapture={onKey} />

{#snippet logo(size: number)}
  <svg width={size} height={size} viewBox="0 0 64 64" aria-hidden="true">
    <path d="M32 12C42 17 53 24 59 33C50 35 41 39 32 47C23 39 14 35 5 33C11 24 22 17 32 12Z" fill="#7DD3A8" />
    <path d="M32 45C33 51 36 55 43 58" fill="none" stroke="#7DD3A8" stroke-width="3.5" stroke-linecap="round" />
    <rect x="26" y="25" width="4" height="9" rx="2" fill="#121418" />
    <rect x="34" y="25" width="4" height="9" rx="2" fill="#121418" />
  </svg>
{/snippet}

{#snippet plus(size: number)}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
{/snippet}

{#snippet baseBanner(task: Task)}
  {@const n = behind[task.id]}
  {@const base = baseName(projects.find((p) => p.id === task.project_id), t("base.word"))}
  {#if n && !task.in_project && !task.draft}
    <div class="base-note" role="status">
      <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 4v13M6.5 12l5.5 5.5 5.5-5.5" /></svg>
      <span class="clip" use:tip={`${n === 1 ? t("base.behind1", { base }) : t("base.behindN", { n, base })} ${t("base.panel")}`}>{n === 1 ? t("base.behind1", { base }) : t("base.behindN", { n, base })}</span>
      <button class="base-pull" disabled={syncing === task.id} aria-label={t("base.pull", { base })} onclick={() => syncBase(task, false)}>
        {#if syncing === task.id}<span class="spin" aria-hidden="true"></span>{/if}{t("base.pullShort")}
      </button>
      {#if task.agent !== "shell"}
        <button class="icon-btn small more-btn" disabled={syncing === task.id} aria-label={t("base.more")} aria-haspopup="menu" aria-expanded={panelMenu?.kind === "base"} onclick={(e) => togglePanelMenu(e, "base", task)}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 10l5 5 5-5" /></svg></button>
      {/if}
    </div>
  {/if}
{/snippet}

<!-- Another task that waits for the user, one click away. -->
{#snippet waitingNote()}
  {#each tasks.filter((tk) => tk.id !== selectedTaskId && statusOf(tk.id) === "waiting").slice(0, 1) as w (w.id)}
    <button class="wait-note" in:fly={{ y: 12, duration: d(220), easing: cubicOut }} use:tip={t("panel.waitingOther", { title: taskName(w) })} onclick={() => openCard(w)}>
      <span class="dot waiting"></span>
      <span class="clip">{t("panel.waitingOther", { title: taskName(w) })}</span>
      <span class="wait-open">{t("panel.open")}</span>
    </button>
  {/each}
{/snippet}

{#snippet xIcon()}
  <svg width="9" height="9" viewBox="0 0 10 10" aria-hidden="true"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" stroke-width="1.4" /></svg>
{/snippet}

<!-- Two side-by-side halves; `side` fills the left (0) or right (1) one. -->
{#snippet splitIcon(size: number, side: 0 | 1 | null = null)}
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" aria-hidden="true">
    <rect x="3" y="4" width="18" height="16" rx="3" />
    <path d="M12 4v16" />
    {#if side !== null}<path d={side === 0 ? "M4.5 6.5h6v11h-6z" : "M13.5 6.5h6v11h-6z"} fill="currentColor" stroke="none" opacity="0.55" />{/if}
  </svg>
{/snippet}

<div class="shell">
  <header class="titlebar" data-tauri-drag-region>
    <button class="icon-btn side-toggle" aria-label={sideOpen ? t("side.hide") : t("side.show")} aria-pressed={!sideOpen} use:tip={`${sideOpen ? t("side.hide") : t("side.show")} · Ctrl+Shift+B`} onclick={toggleSide}>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" aria-hidden="true">
        <rect x="3" y="4" width="18" height="16" rx="3" />
        <path d="M9 4v16" />
        <path class="side-fill" class:on={sideOpen} d="M4.5 6.5h3v11h-3z" fill="currentColor" stroke="none" />
      </svg>
    </button>
    <nav class="where" aria-label={t("where.label")} data-tauri-drag-region>
      <button class="brand" onclick={() => showBoard(hereProject)}>{@render logo(20)}Raya</button>
      {#if hereProject}
        <button class="crumb" aria-current={mode === "board" && !planScreen ? "page" : undefined} use:tip={mode === "tabs" ? `${t("where.toBoard")} · Ctrl+Shift+L` : ""} onclick={() => showBoard(hereProject)}>{hereProject.name}</button>
        {#if mode === "tabs" || starting || openPlan || onDeals}
          {#if mode === "tabs" && taskPlan && taskPlan.lead !== selectedTask?.id}
            <span class="crumb-sep" aria-hidden="true">/</span>
            <button class="crumb" onclick={() => showPlan(taskPlan!, selectedTask?.id)}>{taskPlan.title}</button>
          {/if}
          <span class="crumb-sep" aria-hidden="true">/</span>
          <span class="crumb" aria-current="page">{mode === "tabs" ? (selectedTask ? taskName(selectedTask) : t("where.terminals")) : onDeals ? t("deals.title") : (openPlan?.title ?? (startTask ? taskName(startTask) : t("plan.new")))}</span>
          {#if onDeals ? false : hereTask ? !hereTask.draft : mode === "tabs" && selectedProject}
            <span class="ways" role="group" aria-label={t("where.ways")}>
              <button aria-pressed={mode === "tabs"} onclick={toTerminal}>{t("ask.terminal")}</button>
              <button aria-pressed={mode !== "tabs"} class:waits={!!herePlan && waitsUser(herePlan)} onclick={toPlan}>{t("plan.crumb")}</button>
            </span>
          {/if}
        {/if}
      {/if}
    </nav>
    <button class="search-pill" onclick={() => (showPalette = true)} aria-label={t("pal.placeholder")}>
      <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="M21 21l-4-4" /></svg>
      <span>{t("pal.placeholder")}</span>
      <kbd>Ctrl K</kbd>
    </button>
    <div class="drag" data-tauri-drag-region></div>
    {#if mode === "tabs" || (openPlan && !sideNeeded(openPlan))}
      {@const open = mode === "tabs" ? panelOpen : notesOpen}
      {@const label = mode === "tabs" ? (open ? t("panel.hide") : t("panel.show")) : open ? t("plan.hideSide") : t("plan.showSide")}
      <button class="icon-btn side-toggle panel-toggle" aria-label={label} aria-pressed={!open} use:tip={`${label} · Ctrl+Shift+J`} onclick={() => (mode === "tabs" ? togglePanel() : toggleNotes())} transition:fade={{ duration: d(120) }}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" aria-hidden="true">
          <rect x="3" y="4" width="18" height="16" rx="3" />
          <path d="M15 4v16" />
          <path class="side-fill" class:on={open} d="M16.5 6.5h3v11h-3z" fill="currentColor" stroke="none" />
        </svg>
      </button>
    {/if}
    <button class="icon-btn gear" aria-label={t("side.settings")} use:tip={`${t("side.settings")} · Ctrl+,`} onclick={() => (showSettings = true)}>
      <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
        <path d="M4 6h10M18 6h2M4 12h4M12 12h8M4 18h12M20 18h0" />
        <circle cx="16" cy="6" r="2" />
        <circle cx="10" cy="12" r="2" />
        <circle cx="18" cy="18" r="2" />
      </svg>
    </button>
    <div class="winctl">
      <button aria-label={t("win.min")} onclick={() => win.minimize()}>
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M0 5h10" stroke="currentColor" /></svg>
      </button>
      <button aria-label={t("win.max")} onclick={() => win.toggleMaximize()}>
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><rect x="0.5" y="0.5" width="9" height="9" fill="none" stroke="currentColor" /></svg>
      </button>
      <button class="close" aria-label={t("win.close")} onclick={() => win.close()}>
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" /></svg>
      </button>
    </div>
  </header>

  <div class="body" class:side-resizing={sideResizing}>
    <nav class="sidebar" class:closed={!sideOpen} style:--side-w="{sideW}px" aria-label={t("side.projects")} inert={!sideOpen}>
      <div class="side-head">
        <span>{t("side.projects")}</span>
        <div class="side-head-btns">
          {#if projects.length > 1}
            {@const anyOpen = shownProjects.some((p) => !isCollapsed(p.id))}
            <button
              class="icon-btn"
              aria-label={anyOpen ? t("side.collapseAll") : t("side.expandAll")}
              use:tip={anyOpen ? t("side.collapseAll") : t("side.expandAll")}
              onclick={() => {
                const close = anyOpen;
                shownProjects.forEach((p) => setCollapsed(p.id, close));
              }}
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">
                {#if anyOpen}<path d="M7 20l5-5 5 5M7 4l5 5 5-5" />{:else}<path d="M7 15l5 5 5-5M7 9l5-5 5 5" />{/if}
              </svg>
            </button>
          {/if}
          <button class="icon-btn" aria-label={t("side.addProject")} use:tip={t("side.addProject")} onclick={() => (addingProject = true)}>{@render plus(14)}</button>
        </div>
      </div>
      {#if projects.length}
        <div class="side-filter-wrap">
          <div class="side-filter" role="radiogroup" aria-label={t("side.filter")}>
            <button type="button" role="radio" aria-checked={sideFilter === "all"} class:on={sideFilter === "all"} onclick={() => setSideFilter("all")}>{t("side.filterAll")}</button>
            <button type="button" role="radio" aria-checked={sideFilter === "active"} class:on={sideFilter === "active"} use:tip={t("side.filterActiveTip")} onclick={() => setSideFilter("active")}>
              <span class="fdot working"></span>{t("side.filterActive")}<span class="fnum">{activeTotal}</span>
            </button>
            <button type="button" role="radio" aria-checked={sideFilter === "waiting"} class:on={sideFilter === "waiting"} use:tip={t("side.filterWaitingTip")} onclick={() => setSideFilter("waiting")}>
              <span class="fdot waiting"></span>{t("side.filterWaiting")}<span class="fnum">{waitingTotal}</span>
            </button>
          </div>
        </div>
      {/if}

      <div class="projects">
        {#if projects.length === 0}
          <p class="empty-side">{t("side.empty")}</p>
        {:else if shownProjects.length === 0}
          <p class="empty-side">{sideFilter === "waiting" ? t("side.filterNoneWaiting") : t("side.filterNoneActive")}</p>
        {/if}
        {#each shownProjects as project (project.id)}
          {@const projectTasks = tasks.filter((tk) => tk.project_id === project.id && inFilter(tk.id))}
          {@const counts = projectCounts[project.id]}
          <div class="project">
            <div class="project-row">
              <button class="icon-btn small fold" aria-expanded={!isCollapsed(project.id)} aria-label="{isCollapsed(project.id) ? t('side.expand') : t('side.collapse')}: {project.name}" onclick={() => setCollapsed(project.id, !isCollapsed(project.id))}>
                <svg class:closed={isCollapsed(project.id)} width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M6 9l6 6 6-6" /></svg>
              </button>
              <button class="project-open" class:on={mode === "board" && project.id === boardProject?.id} aria-current={mode === "board" && project.id === boardProject?.id ? "page" : undefined} onclick={() => showBoard(project)}>
                <span class="pname">{project.name}</span>
                {#if isMulti(project)}
                  <span class="repos-ico" use:tip={t("side.reposTip", { list: listOf(project.repos!.map((r) => r.dir)) })} aria-label={t("side.reposTip", { list: listOf(project.repos!.map((r) => r.dir)) })}>
                    <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 3 2 8l10 5 10-5z" /><path d="m2 13 10 5 10-5" /><path d="m2 18 10 5 10-5" /></svg>
                  </span>
                {/if}
                <!-- What is going on inside, when the list does not show it (collapsed or filtered). -->
                {#if counts && (isCollapsed(project.id) || sideFilter !== "all")}
                  <span class="proj-counts" aria-label={t("side.countsLabel", { w: counts.w, a: counts.a })}>
                    {#if counts.w}<span class="pc working"><i></i>{counts.w}</span>{/if}
                    {#if counts.a}<span class="pc waiting"><i></i>{counts.a}</span>{/if}
                  </span>
                {/if}
              </button>
              <!-- Where it lives gives way to what is going on in it (the name keeps its room). -->
              {#if !(counts && (isCollapsed(project.id) || sideFilter !== "all"))}
                {#if !project.git && !isMulti(project)}<span class="loc plain">{t("side.noGit")}</span>{/if}
                {#if project.location.kind !== "local"}<span class="loc" class:wsl={project.location.kind === "wsl"}>{project.location.kind === "wsl" ? "WSL" : "Windows"}</span>{/if}
              {/if}
              <button class="icon-btn small project-del" aria-label="{t('side.removeProject')}: {project.name}" use:tip={t("side.removeProject")} onclick={() => removeProject(project)}>
                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13" /></svg>
              </button>
              <button class="icon-btn small" aria-label={t("side.newTaskIn", { name: project.name })} use:tip={t("side.newTask")} onclick={() => newTask(project)}>{@render plus(13)}</button>
            </div>
            {#if !isCollapsed(project.id)}
              <div class="tasks" transition:fly={{ y: -4, duration: d(160) }}>
                {#each projectTasks as task (task.id)}
                  {@const st = statusOf(task.id)}
                  {@const line = leads.has(task.id) ? brief(leads.get(task.id)!, project.base_branch, st !== "working") : null}
                  <div class="task" class:selected={mode === "tabs" ? task.id === selectedTaskId : task.id === hereTask?.id} in:fly={{ x: -8, duration: d(200), easing: cubicOut }}>
                    {#if renaming?.id === task.id}
                    <div class="task-main">
                      <span class="dot {st}"></span>
                      <span class="task-text">
                      <input
                        class="task-rename"
                        maxlength="120"
                        aria-label={t("side.renameTask")}
                        bind:value={renaming.value}
                        {@attach (el: HTMLInputElement) => {
                          const id = setTimeout(() => (el.focus(), el.select()), 60);
                          return () => clearTimeout(id);
                        }}
                        onkeydown={(e) => {
                          e.stopPropagation();
                          if (e.key === "Enter" && !e.isComposing) renameTask(task, renaming?.value ?? "");
                          else if (e.key === "Escape") renaming = null;
                        }}
                        onblur={() => renaming?.id === task.id && renameTask(task, renaming.value)}
                      />
                      <span class="task-sub" class:waits={!task.draft && st === "waiting"}>{agentLabel[task.agent]} · {task.draft ? t("raias.notStarted") : t(`status.${st}`)}</span>
                      </span>
                    </div>
                    {:else}
                    <button
                      class="task-main"
                      onclick={() => openCard(task)}
                      oncontextmenu={(e) => openTaskMenu(e, task, task.id)}
                      ondblclick={() => !task.draft && (renaming = { id: task.id, value: taskName(task) })}
                      onkeydown={(e) => e.key === "F2" && !task.draft && (renaming = { id: task.id, value: taskName(task) })}
                    >
                      <span class="dot {st}"></span>
                      <span class="task-text">
                        <span class="task-title">
                          {taskName(task)}
                        </span>
                        <span class="task-sub" class:waits={line ? line.warn : !task.draft && st === "waiting"}>{line ? line.text : `${agentLabel[task.agent]} · ${task.draft ? t("raias.notStarted") : t(`status.${st}`)}`}</span>
                      </span>
                    </button>
                    {/if}
                    <button class="icon-btn small task-del" aria-label="{t('side.deleteTask')}: {taskName(task)}" use:tip={t("side.deleteTask")} onclick={() => removeTask(task)}>
                      <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13" /></svg>
                    </button>
                  </div>
                {:else}
                  {#if sideFilter === "all"}<div class="no-tasks">
                    {t("side.noTasks")}
                    <button class="link" onclick={() => newTask(project)}>{t("side.firstTask")}</button>
                    ·
                    <button class="link" onclick={() => removeProject(project)}>{t("side.removeProject")}</button>
                  </div>{/if}
                {/each}
                <!-- Terminals opened in the project folder itself, not in a task: listed here so
                     they can be reached from any other project. -->
                {#each sideFilter === "all" ? tabs.filter((tb) => tb.projectId === project.id && !tb.taskId) : [] as tb (tb.id)}
                  <div class="task" class:selected={mode === "tabs" && !selectedTaskId && tb.id === activeTabId}>
                    <button class="task-main" onclick={() => selectTab(tb)}>
                      <span class="mono prompt-ico side-prompt">&gt;_</span>
                      <span class="task-text">
                        <span class="task-title">{t("side.projectTerminal")}</span>
                        <span class="task-sub">{t("side.projectTerminalSub")}</span>
                      </span>
                    </button>
                    <button class="icon-btn small task-del" aria-label={t("tabs.close")} use:tip={t("tabs.close")} onclick={() => closeTab(tb.id)}>{@render xIcon()}</button>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {/each}
      </div>

      <div class="side-foot">
        <button class="new-task" disabled={!hereProject} onclick={() => newTask(hereProject)}>
          {@render plus(14)}
          {t("side.newTask")}
          <span class="keys"><kbd>Ctrl</kbd><kbd>⇧</kbd><kbd>N</kbd></span>
        </button>
      </div>
    </nav>
    {#if sideOpen}
      <div
        class="side-grip"
        role="separator"
        tabindex="0"
        aria-orientation="vertical"
        aria-label={t("side.resize")}
        aria-valuenow={sideW}
        aria-valuemin={220}
        aria-valuemax={520}
        use:tip={t("side.resizeTip")}
        onpointerdown={startSideDrag}
        ondblclick={resetSideW}
        onkeydown={sideKey}
      ></div>
    {/if}

    <main class="center" class:lanes={onBoard}>
      {#if onBoard && boardProject}
        <div class="lanes-area">
          {#if starting}
            {#await import("./lib/plan/Start.svelte") then { default: Start }}
              {@const project = boardProject}
              {@const own = startTask}
              {#key own?.id ?? project.id}
                <Start
                  {project}
                  task={own}
                  bind:text={() => asked(own?.id), (v) => setAsk(own?.id, v)}
                  talk={talkState}
                  onTalk={toggleVoice}
                  onPlan={(skill, agent) => (own ? attachPlan(own, skill) : newPlan(project, skill, agent))}
                  onTask={(text) => (own ? askThere(own, text) : newTask(project, "new", null, text))}
                />
              {/key}
            {/await}
          {:else if onDeals}
            {@const project = boardProject}
            {#await import("./lib/plan/Deals.svelte") then { default: DealsView }}
              {#key project.id}
                <DealsView
                  {project}
                  {deals}
                  base={baseName(project, t("base.word"))}
                  onDo={settle}
                  onOpen={(id) => {
                    const tk = tasks.find((x) => x.id === id);
                    if (tk) openTask(tk);
                  }}
                  onAsk={(text) => {
                    boardText = joined(boardText, text);
                    planScreen = { start: null };
                  }}
                />
              {/key}
            {/await}
          {:else if openPlan}
            {@const p = openPlan}
            {@const wake = [p.lead, ...(p.finding ? [p.finding.by] : [])]}
            {#await import("./lib/plan/PlanView.svelte") then { default: PlanView }}
              {#key p.id}
                <PlanView
                  plan={p}
                  {tasks}
                  {statuses}
                  base={baseName(boardProject, t("base.word"))}
                  closed={!notesOpen && !sideNeeded(p)}
                  onShowSide={() => notesOpen || toggleNotes(true)}
                  leadOpen={tabs.some((tb) => tb.kind === "agent" && tb.taskId === p.lead && tb.alive)}
                  talk={talkState}
                  onTalk={toggleVoice}
                  onSink={(sink) => (planSink = sink)}
                  onNote={(text, files, send) => decide(() => api.planNoteAdd(p.id, text, files, send), send && p.phase !== "running" ? [p.lead] : [])}
                  onNoteSend={(id) => decide(() => api.planNoteSend(p.id, id), p.phase !== "running" ? [p.lead] : [])}
                  onNoteRemove={(id) => decide(() => api.planNoteRemove(p.id, id))}
                  onPickFiles={() => pickFiles(p.project_id)}
                  onImage={(bytes, ext) => api.pasteImage(p.project_id, bytes, ext, true).catch((e) => (say(errorText(e), true), ""))}
                  onAnswer={(answers) => decide(() => api.planAnswer(p.id, answers), [p.lead])}
                  onSay={(text) => decide(() => api.planSay(p.id, text), [p.lead])}
                  onStart={(list, proofs, answers) => decide(() => api.planStart(p.id, list, proofs, answers, settings.install_deps), p.skill === "rasante" ? [p.lead] : [])}
                  onFinding={(answer, keep) => decide(() => api.planAnswerFinding(p.id, answer, keep), wake)}
                  onChange={(apply) => decide(() => api.planChange(p.id, apply, settings.install_deps))}
                  onOpen={(id) => {
                    const tk = tasks.find((x) => x.id === id);
                    if (tk) openTask(tk);
                  }}
                  onChanges={(id) => {
                    const tk = tasks.find((x) => x.id === id);
                    if (!tk) return;
                    openTask(tk);
                    if (!panelOpen) togglePanel();
                  }}
                  onStartTask={(id) => {
                    const tk = tasks.find((x) => x.id === id);
                    if (tk && boardProject) startWaiting(tk, boardProject, true);
                  }}
                />
              {/key}
            {/await}
          {:else}
          {#await import("./lib/raias/Board.svelte") then { default: Board }}
            <Board
              project={boardProject}
              {tasks}
              {plans}
              {deals}
              onDeals={showDeals}
              {statuses}
              {behind}
              bind:text={boardText}
              talk={talkState}
              onTalk={toggleVoice}
              onAsk={() => (planScreen = { start: null })}
              onTerminal={newShell}
              onOpen={openFromBoard}
              onMove={moveCard}
              onStart={(tk) => newTask(boardProject, "start", tk)}
              onStartNow={startNow}
              onAddDraft={() => newTask(boardProject, "draft")}
              onEditColumns={() => (editColumnsFor = boardProject)}
              onStopWaiting={stopWaiting}
            />
          {/await}
          {/if}
        </div>
      {/if}
      {#if mode === "tabs"}
        <div class="tabstrip" role="tablist">
          {#each stripTabs as tab (tab.id)}
            {@const st = tab.taskId ? statusOf(tab.taskId) : null}
            {@const side = pair ? pair.indexOf(tab.id) : -1}
            <div class="tab" data-tab={tab.id} class:active={shown(tab.id)} class:half={side >= 0 && tab.id !== activeTabId} role="presentation" in:fly={{ y: 6, duration: d(180), easing: cubicOut }}>
              {#if renaming?.id === tab.id}
                <!-- A field can't sit inside the tab's button: renaming takes the button's place. -->
                <div class="tab-btn renaming">
                  {#if tab.md}<span class="mono md-ico">MD</span>{:else}<span class="dot {st}"></span>{/if}
                  <input
                    class="tab-rename"
                    class:mono={!!tab.md}
                    aria-label={tab.md ? t("md.rename") : t("side.renameTask")}
                    bind:value={renaming.value}
                    {@attach (el: HTMLInputElement) => {
                      // After the note's own focus, which the double-click also asked for.
                      const id = setTimeout(() => (el.focus(), el.select()), 60);
                      return () => clearTimeout(id);
                    }}
                    onkeydown={(e) => {
                      e.stopPropagation();
                      if (e.key === "Enter" && !e.isComposing) commitRename(tab, renaming?.value ?? "");
                      else if (e.key === "Escape") renaming = null;
                    }}
                    onblur={() => renaming?.id === tab.id && commitRename(tab, renaming.value)}
                  />
                </div>
              {:else}
                <button role="tab" aria-selected={tab.id === activeTabId} class="tab-btn" onclick={() => selectTab(tab)} ondblclick={() => startRename(tab)} oncontextmenu={(e) => tab.kind === "agent" && openTaskMenu(e, tasks.find((tk) => tk.id === tab.taskId), tab.id)}>
                  {#if tab.kind === "agent"}<span class="dot {st}"></span>{:else if tab.kind === "md"}<span class="mono md-ico">MD</span>{:else}<span class="mono prompt-ico">&gt;_</span>{/if}
                  <span class="tab-title" class:dead={!tab.alive}>{tabTitle(tab)}</span>
                  {#if side >= 0}<span class="tab-side">{@render splitIcon(14, side as 0 | 1)}<span class="sr-only">{side === 0 ? t("tabs.leftHalf") : t("tabs.rightHalf")}</span></span>{/if}
                </button>
              {/if}
              <button class="tab-x" aria-label={t("tabs.close")} onclick={() => closeTab(tab.id)}>{@render xIcon()}</button>
            </div>
          {/each}
          <button class="icon-btn new-btn" class:open={!!newMenu} aria-label={t("tabs.new")} aria-haspopup="menu" aria-expanded={!!newMenu} use:tip={t("tabs.new")} onclick={toggleNewMenu}>{@render plus(14)}</button>
          {#if stripTabs.length}
            <div class="strip-end">
              <div class="voice-wrap">
                <button
                  class="voice-btn"
                  class:rec={voice.phase === "recording"}
                  class:busy={voice.phase === "transcribing" || voice.phase === "downloading"}
                  disabled={voice.phase === "transcribing" || voice.phase === "downloading" || (!activeTabId && voice.phase === "idle")}
                  aria-pressed={voice.phase === "recording"}
                  aria-label={voice.phase === "recording" ? t("voice.stop") : t("voice.talk")}
                  use:tip={voice.phase === "recording" ? `${t("voice.stop")} · ${voiceKeys}` : `${t("voice.tip")} · ${voiceKeys}`}
                  onclick={toggleVoice}
                >
                  {#if voice.phase === "recording"}
                    <span class="rec-dot" aria-hidden="true"></span>
                    <span class="mono">{Math.floor(recorder.seconds / 60)}:{String(recorder.seconds % 60).padStart(2, "0")}</span>
                    <span class="wave" aria-hidden="true">{#each recorder.levels as l, i (i)}<i style="height:{3 + l * 11}px"></i>{/each}</span>
                  {:else if voice.phase === "transcribing"}
                    <span class="spin" aria-hidden="true"></span>{t("voice.transcribing")}
                  {:else if voice.phase === "downloading"}
                    <span class="spin" aria-hidden="true"></span>{voice.total ? Math.round((voice.got / voice.total) * 100) : 0}%
                  {:else}
                    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5 11a7 7 0 0 0 14 0M12 18v3" /></svg>
                    {t("voice.talk")}
                  {/if}
                </button>
              </div>
              <button
                class="icon-btn split-btn"
                class:on={!!pair}
                disabled={!activeTabId}
                aria-pressed={!!pair}
                aria-label={t("tabs.split")}
                use:tip={`${pair ? t("tabs.unsplit") : t("tabs.split")} · Ctrl+Shift+D`}
                onclick={toggleSplit}>{@render splitIcon(16)}</button
              >
            </div>
          {/if}
        </div>

        <!-- Split: each half's header names its terminal, and one bar for two halves would describe only one. -->
        {#if !pair && selectedTask && tabs.find((tb) => tb.id === activeTabId)?.taskId === selectedTask.id}
          <div class="taskbar mono">
            {#if selectedTask.branch}<span class="hl">{selectedTask.branch}</span>{/if}
            <span title={selectedTask.worktree}>{selectedTask.worktree}</span>
            <span>{selectedProject ? locationLabel(selectedProject.location) : ""}</span>
          </div>
        {/if}
      {/if}

      <div
        class="stage"
        class:is-board={onBoard}
        class:is-split={mode === "tabs" && !!pair}
        class:split-dragging={splitDragging && mode === "tabs" && !!pair}
      >
        <div class="layer">
          {#each tabs as tab (tab.id)}
            {@const st = tab.taskId ? statusOf(tab.taskId) : null}
            <div
              class="pane"
              data-tab={tab.id}
              class:active={shown(tab.id)}
              class:focused={mode === "tabs" && !!pair && tab.id === activeTabId}
              style={boxStyle(tab.id)}
              role="presentation"
              data-task={tab.kind === "agent" && tab.taskId ? tab.taskId : undefined}
              onpointerdown={() => focusHalf(tab)}
              onfocusin={() => focusHalf(tab)}
            >
              <div class="card-head">
                {#if tab.kind === "agent"}<span class="dot {st}"></span>{:else if tab.kind === "md"}<span class="mono md-ico">MD</span>{:else}<span class="mono prompt-ico">&gt;_</span>{/if}
                <span class="card-title">{tabTitle(tab)}</span>
                {#if tab.kind === "agent" && isLinked(tab.taskId)}<span class="who mono">{at(tab.taskId ?? "")}</span>{/if}
                {#if tab.kind === "agent" && isLead(tab.taskId)}<span class="lead-badge">{t("link.lead")}</span>{/if}
                {#if st && tab.kind === "agent"}<span class="card-sub">{t(`status.${st}`)}</span>{/if}
                <button class="tab-x" aria-label={t("tabs.close")} onclick={() => closeTab(tab.id)}>{@render xIcon()}</button>
              </div>
              <div class="pane-body">
                {#if tab.kind === "md" && tab.md}
                  <MarkdownView
                    tabId={tab.id}
                    projectId={tab.projectId}
                    taskId={tab.taskId}
                    name={tab.md.name}
                    path={tab.md.path}
                    fresh={tab.md.fresh}
                    visible={mode === "tabs" && shown(tab.id)}
                    focus={tab.id === activeTabId && mode === "tabs"}
                    refocus={focusTick}
                    onError={noteError}
                  />
                {:else}
                <TerminalView
                  termId={tab.id}
                  visible={mode === "tabs" && shown(tab.id)}
                  focus={tab.id === activeTabId && !renaming && mode === "tabs"}
                  start={tab.start}
                  onSubmit={() => ranCommand(tab)}
                  refocus={focusTick}
                  saveImage={(bytes, ext) =>
                    api.pasteImage(tab.projectId, bytes, ext).catch((e) => {
                      say(errorText(e), true);
                      return "";
                    })}
                />
                {/if}
              </div>
            </div>
          {/each}

          {#if mode === "tabs" && pair}
            <div
              class="splitter"
              style:left="{splitRatio * 100}%"
              role="separator"
              tabindex="0"
              aria-orientation="vertical"
              aria-label={t("tabs.divider")}
              aria-valuenow={Math.round(splitRatio * 100)}
              aria-valuemin={20}
              aria-valuemax={80}
              use:tip={t("tabs.dividerTip")}
              onpointerdown={startSplitDrag}
              ondblclick={resetSplit}
              onkeydown={splitKey}
            ></div>
          {/if}

        </div>

        {#if mode === "tabs" && tabs.length > 0 && stripTabs.length === 0 && selectedProject}
          <!-- Other projects have terminals open, this one has none. -->
          <div class="strip-empty" in:fade={{ duration: d(160) }}>
            <p>{t("tabs.emptyProject", { p: selectedProject.name })}</p>
            <div class="strip-empty-row">
              {#if selectedTask && !selectedTask.draft}
                <button class="btn primary" onclick={() => openTask(selectedTask!)}>{t("tabs.openTask", { task: taskName(selectedTask) })}</button>
              {:else}
                <button class="btn primary" onclick={() => newTask(selectedProject)}>{t("side.newTask")}</button>
              {/if}
              <button class="btn" onclick={() => openShell()}>{t("tabs.newTerminal")}</button>
            </div>
          </div>
        {/if}
        {#if tabs.length === 0 && !onBoard}
          <div class="welcome" in:fade={{ duration: d(200) }}>
            <div class="welcome-logo">{@render logo(44)}</div>
            <h1>{t("welcome.title")}</h1>
            <p class="welcome-sub">{t("welcome.sub")}</p>
            <ol class="steps">
              <li class:done={projects.length > 0}>
                <span class="num">{#if projects.length > 0}✓{:else}1{/if}</span>
                <div>
                  <strong>{t("welcome.step1")}</strong>
                  <p>{t("welcome.step1.p")}</p>
                </div>
                {#if projects.length === 0}
                  <button class="btn primary" onclick={() => (addingProject = true)}>{t("side.addProject")}</button>
                {:else}
                  <span class="done-tag">{t("welcome.done")}</span>
                {/if}
              </li>
              <li class:dim={projects.length === 0}>
                <span class="num">2</span>
                <div>
                  <strong>{t("welcome.step2")}</strong>
                  <p>{t("welcome.step2.p")}</p>
                </div>
                <button class="btn" class:primary={projects.length > 0} disabled={projects.length === 0} onclick={() => newTask(selectedProject)}>{t("side.newTask")}</button>
              </li>
              <li class:dim={tasks.length === 0}>
                <span class="num">3</span>
                <div>
                  <strong>{t("welcome.step3")}</strong>
                  <p>{t("welcome.step3.p")}</p>
                </div>
              </li>
            </ol>
            <div class="shortcuts">
              <span class="sc-title">{t("welcome.shortcuts")}</span>
              <span class="sc"><span class="keys"><kbd>Ctrl</kbd><kbd>⇧</kbd><kbd>N</kbd></span>{t("keys.newTask")}</span>
              <span class="sc"><span class="keys"><kbd>Ctrl</kbd><kbd>⇧</kbd><kbd>T</kbd></span>{t("keys.terminal")}</span>
              <span class="sc"><span class="keys"><kbd>Ctrl</kbd><kbd>⇧</kbd><kbd>L</kbd></span>{t("keys.board")}</span>
              <span class="sc"><span class="keys"><kbd>Ctrl</kbd><kbd>,</kbd></span>{t("side.settings")}</span>
            </div>
          </div>
        {/if}

      </div>
    </main>

    {#if mode === "tabs" && panelOpen}
      <aside class="panel" aria-label={t("panel.changes")} transition:fly={{ x: 24, duration: d(220), easing: cubicOut }}>
        {#if selectedTask && selectedProject}
          {@const task = selectedTask}
          {@const git = hasGit(selectedProject)}
          {@const canMerge = git && !task.in_project}
          {@const canPr = git && ((!task.in_project && (!isMulti(selectedProject) || !!task.branch)) || (!!task.branch && task.branch !== selectedProject.base_branch))}
          <div class="p-head">
            <h2>{!changes.length || !git ? t("panel.changes") : changes.length === 1 ? t("panel.file") : t("panel.files", { n: changes.length })}</h2>
            {#if git && (totals.added || totals.removed)}<span class="mono p-sum"><span class="add">+{totals.added}</span> <span class="del">−{totals.removed}</span></span>{/if}
            <span class="p-tools">
              {#if git}<button class="icon-btn" aria-label={t("panel.diff")} use:tip={t("panel.diff")} onclick={() => showDiff()}><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 4v9M7.5 8.5h9M7.5 19h9" /></svg></button>{/if}
              <button class="icon-btn" disabled={busyAction !== ""} aria-label={t("panel.vscode")} use:tip={t("panel.vscode")} onclick={() => openIn("code", task)}><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M8 7l-5 5 5 5M16 7l5 5-5 5" /></svg></button>
              <button class="icon-btn" disabled={busyAction !== ""} aria-label={t("panel.openFolder")} use:tip={t("panel.openFolder")} onclick={() => openIn("folder", task)}><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg></button>
            </span>
          </div>
          {#if git}{@render baseBanner(task)}{/if}
          <div class="p-body">
            {#if !git}
              <p class="muted small">{t("panel.noGit")}</p>
            {:else if changes.length === 0}
              {#if changesError}<p class="muted small err-text">{changesError}</p>{:else}<p class="muted small">{t("panel.nothing")}</p>{/if}
            {:else}
              {#if changesError}<p class="muted small err-text">{changesError}</p>{/if}
              <div class="files mono">
              {#each changes.slice(0, 40) as c, i ((c.repo ?? "") + "/" + c.path)}
                {#if c.repo && c.repo !== changes[i - 1]?.repo}
                  {@const rb = (selectedTask.repos ?? selectedProject?.repos)?.find((r) => r.dir === c.repo)?.base_branch}
                  <div class="repo-head" use:tip={rb ? `${c.repo} · ${t("panel.repoBase", { b: rb })}` : c.repo}>
                    <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>
                    <span class="repo-name">{repoLabel(c.repo)}</span>
                  </div>
                {/if}
                {@const cut = c.path.lastIndexOf("/") + 1}
                <button type="button" class="file" class:in-repo={!!c.repo} title={c.path} onclick={() => showDiff(c)}>
                  <span class="fpath"><span class="fname">{c.path.slice(cut)}</span>{#if cut}<span class="fdir">{c.path.slice(0, cut - 1)}</span>{/if}</span>
                  {#if c.kind === "new"}<span class="add">{t("panel.new")}</span>
                  {:else if c.kind === "binary"}<span class="muted">{t("panel.binary")}</span>
                  {:else}<span>{#if c.added}<span class="add">+{c.added}</span>{/if} {#if c.removed}<span class="del">−{c.removed}</span>{/if}</span>{/if}
                </button>
              {/each}
                {#if changes.length > 40}<div class="muted more-files">{t("panel.more", { n: changes.length - 40 })}</div>{/if}
              </div>
            {/if}
          </div>
          {@render waitingNote()}
          <div class="p-foot">
            <div class="p-meta mono">
              {#if task.branch}<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="7" r="2" /><path d="M6 7v10M18 9c0 4-4 5-12 6" /></svg><span class="clip" use:tip={task.in_project ? `${task.branch} · ${t("panel.inProject")}` : task.branch}>{task.branch}</span>{/if}
              <span class="p-port" use:tip={t("panel.portHint")}>:{task.port}</span>
            </div>
            {#if canMerge || canPr}
              <!-- One way to deliver in front; with nothing to deliver yet it stays quiet. -->
              <div class="deliver" class:quiet={changes.length === 0}>
                {#if canMerge}
                  <button class="go" disabled={busyAction !== ""} onclick={() => mergeTask(task, selectedProject)}>
                    {#if busyAction === "merge" || busyAction === "pr"}<span class="spin" aria-hidden="true"></span>{:else}<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="12" r="2" /><path d="M6 7v10M6 9c0 3 3 3 10 3" /></svg>{/if}
                    <span class="clip">{busyAction === "merge" ? t("panel.merging") : busyAction === "pr" ? t("panel.prBusy") : t("panel.merge", { b: baseName(selectedProject, t("base.word")) })}</span>
                  </button>
                  {#if canPr}<button class="go more-btn" disabled={busyAction !== ""} aria-label={t("panel.moreDeliver")} aria-haspopup="menu" aria-expanded={panelMenu?.kind === "deliver"} onclick={(e) => togglePanelMenu(e, "deliver", task)}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M7 10l5 5 5-5" /></svg></button>{/if}
                {:else}
                  <button class="go" disabled={busyAction !== ""} onclick={() => prTask(task, selectedProject)}>
                    {#if busyAction === "pr"}<span class="spin" aria-hidden="true"></span>{:else}<svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="19" r="2" /><path d="M6 7v10M18 17V9a3 3 0 0 0-3-3h-4M13 4l-2 2 2 2" /></svg>{/if}
                    {busyAction === "pr" ? t("panel.prBusy") : t("panel.pr")}
                  </button>
                {/if}
              </div>
            {/if}
          </div>
        {:else}
          <div class="p-head"><h2>{t("panel.changes")}</h2></div>
          <div class="p-body"><p class="muted small">{t("panel.pick")}</p></div>
          {@render waitingNote()}
        {/if}
      </aside>
    {/if}
  </div>

  <footer class="statusbar">
    {#if platform.os !== "windows"}{:else if wslDistro}<span><span class="ok">●</span> WSL {wslDistro}</span>{:else}<span>{t("bar.noWsl")}</span>{/if}
    <button type="button" class="bar-link" use:tip={t("side.filterActiveTip")} onclick={() => (setSideFilter(sideFilter === "active" ? "all" : "active"), sideOpen || toggleSide())}>{runningAgents === 1 ? t("bar.agent") : t("bar.agents", { n: runningAgents })}</button>
    {#if waitingCount > 0}<button type="button" class="bar-link warn" use:tip={t("side.filterWaitingTip")} onclick={() => (setSideFilter(sideFilter === "waiting" ? "all" : "waiting"), sideOpen || toggleSide())}>{t("bar.waiting", { n: waitingCount })}</button>{/if}
    {#if claudeUsage && settings.claude_usage}
      <span class="usage" use:tip={usageTip(claudeUsage)}>
        <span class="u-name">Claude</span>
        {#if claudeUsage.session}
          <span class="u-item {level(claudeUsage.session.used)}">{t("bar.claudeSession")} <i class="u-bar"><b style="width:{pct(claudeUsage.session.used)}%"></b></i> {pct(claudeUsage.session.used)}%</span>
        {/if}
        {#if claudeUsage.week}
          <span class="u-item {level(claudeUsage.week.used)}">{t("bar.claudeWeek")} <i class="u-bar"><b style="width:{pct(claudeUsage.week.used)}%"></b></i> {pct(claudeUsage.week.used)}%</span>
        {/if}
      </span>
    {/if}
    <span class="mem" use:tip={t("bar.memHint")}>{memory === null ? "" : t("bar.mem", { n: memory })}</span>
  </footer>

  {#if updater.available && !updater.dismissed}
    {@const notes = releaseNotes(updater.available.notes, i18n.lang)}
    <div class="update" role="status" aria-labelledby="upd-title" transition:fly={{ y: 16, duration: d(260), easing: cubicOut }}>
      <div class="upd-head">
        <div class="upd-icon">{@render logo(22)}</div>
        <div class="upd-text">
          <strong id="upd-title">{t("upd.available", { v: updater.available.version })}</strong>
          <span>{updater.current ? t("upd.current", { v: updater.current }) : ""}</span>
        </div>
        {#if updater.phase !== "downloading" && updater.phase !== "installing"}
          <button class="upd-close" aria-label={t("upd.later")} use:tip={t("upd.later")} onclick={() => (updater.dismissed = true)}>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18" /></svg>
          </button>
        {/if}
      </div>
      {#if notes.length}
        <ul class="upd-notes">
          {#each notes as item, i (i)}<li>{item}</li>{/each}
        </ul>
      {/if}
      {#if updater.phase === "downloading"}
        <div class="upd-progress">
          <span>{t("upd.downloading", { p: Math.round(updater.progress * 100) })}</span>
          <div class="upd-bar"><i style="width:{updater.progress * 100}%"></i></div>
        </div>
      {:else if updater.phase === "installing"}
        <div class="upd-progress"><span>{t("upd.installing")}</span></div>
      {:else}
        <div class="upd-actions">
          {#if updater.phase === "error"}<span class="upd-err">{t("upd.failed")}</span>{/if}
          <button class="btn ghost" onclick={() => (updater.dismissed = true)}>{t("upd.later")}</button>
          <button class="btn primary" onclick={installUpdate}>{updater.phase === "error" ? t("upd.retry") : t("upd.update")}</button>
        </div>
      {/if}
    </div>
  {/if}

  {#if toast}
    {#key toast.n}
      <div class="toast" class:bad={toast.bad} role="status" in:fly={{ y: 12, duration: d(220), easing: cubicOut }} out:fade={{ duration: d(150) }}>{toast.text}</div>
    {/key}
  {/if}
</div>

{#if newTaskFor}
  <NewTaskDialog
    project={newTaskFor}
    variant={newTaskVariant}
    text={newTaskText}
    draftTask={draftToStart}
    hereTask={taskName(tasks.find((tk) => tk.project_id === newTaskFor!.id && tk.in_project && !tk.draft && hasGit(newTaskFor) && leads.get(tk.id)?.skill !== "mergulho")) || null}
    waitable={tasks.filter((tk) => tk.project_id === newTaskFor!.id && !tk.draft && !tk.in_project && tk.branch && tk.branch !== newTaskFor!.base_branch && tk.pr?.state !== "merged")}
    onClose={() => (newTaskFor = null)}
    onCreated={(task) => {
      const variant = newTaskVariant;
      newTaskFor = null;
      if (newTaskText) boardText = "";
      const tk = replaceTask(task);
      if (variant === "draft") return say(t("msg.draftSaved"));
      if (task.draft) return say(t("base.waitSaved", { task: taskName(tasks.find((x) => x.id === task.after?.task)), base: projects.find((p) => p.id === task.project_id)?.base_branch ?? "main" }));
      openTask(tk);
    }}
  />
{/if}
{#if linksOf}
  {@const lead = linksOf}
  {#await import("./lib/LinksDialog.svelte") then { default: LinksDialog }}
    <LinksDialog
      task={lead}
      others={tasks.filter((tk) => tk.id !== lead.id && !tk.draft && tk.agent !== "shell")}
      {links}
      paused={linksPaused}
      onToggle={(to) => toggleLink(lead, to)}
      onPause={togglePauseLinks}
      onClose={() => (linksOf = null)}
    />
  {/await}
{/if}
{#if editColumnsFor}
  {@const proj = editColumnsFor}
  {#await import("./lib/raias/EditColumns.svelte") then { default: EditColumns }}
    <EditColumns project={proj} columns={proj.board?.columns ?? []} onClose={() => (editColumnsFor = null)} onSave={(cols) => saveColumns(proj, cols)} />
  {/await}
{/if}
{#if addingProject}
  <AddProjectDialog
    {distros}
    onClose={() => (addingProject = false)}
    onAdded={(p, closed) => {
      projects.push(p);
      if (closed) return;
      addingProject = false;
      newTask(p);
    }}
  />
{/if}
<!-- Outside the tab strip, which scrolls sideways and would cut it off. -->
{#if newMenu}
  <div class="new-menu" role="menu" aria-label={t("tabs.new")} style:top="{newMenu.top}px" style:left="{newMenu.left}px">
    {#if newMenu.files === null}
      <button type="button" role="menuitem" onclick={() => ((newMenu = null), openShell())}>
        <span class="mono prompt-ico">&gt;_</span>{t("tabs.newTerminal")}<kbd class="mono">Ctrl+Shift+T</kbd>
      </button>
      <button type="button" role="menuitem" onclick={() => openNote()}>
        <span class="mono md-ico">MD</span>{t("md.new")}<kbd class="mono">Ctrl+Shift+M</kbd>
      </button>
      <div class="menu-sep"></div>
      <button type="button" role="menuitem" onclick={listNotes}>
        <svg width="14" height="14" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linejoin="round"><path d="M4 1.8h5.2L12.5 5v9.2H4z" /><path d="M9 1.8V5h3.5" /></svg>{t("md.open")}
      </button>
    {:else}
      <div class="menu-head">{t("md.inFolder")}</div>
      {#each newMenu.files as f (f.name)}
        <button type="button" role="menuitem" onclick={() => openNote(f)}><span class="mono md-ico">MD</span><span class="menu-name">{f.name}</span></button>
      {:else}
        <p class="menu-empty">{t("md.none")}</p>
      {/each}
    {/if}
  </div>
{/if}
{#if panelMenu}
  {@const pm = panelMenu}
  <div class="new-menu task-menu" role="menu" aria-label={pm.kind === "base" ? t("base.more") : t("panel.moreDeliver")} style:right="{pm.right}px" style:top={pm.top ? `${pm.top}px` : null} style:bottom={pm.bottom ? `${pm.bottom}px` : null} {@attach (el: HTMLElement) => el.querySelector("button")?.focus()}>
    {#if pm.kind === "base"}
      <button type="button" role="menuitem" onclick={() => pickPanel((task) => syncBase(task, true))}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 5h16v11H9l-5 4z" /></svg>{t("base.ask")}</button>
    {:else}
      <button type="button" role="menuitem" onclick={() => pickPanel((task) => prTask(task, projects.find((p) => p.id === task.project_id) ?? null))}><svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="19" r="2" /><path d="M6 7v10M18 17V9a3 3 0 0 0-3-3h-4M13 4l-2 2 2 2" /></svg>{t("panel.pr")}</button>
    {/if}
  </div>
{/if}
{#if taskMenu}
  <div class="new-menu task-menu" role="menu" aria-label={t("side.taskMenu")} style:top="{taskMenu.top}px" style:left="{taskMenu.left}px" {@attach (el: HTMLElement) => el.querySelector("button")?.focus()}>
    {#if !taskMenu.task.draft}
      <button type="button" role="menuitem" onclick={() => pick((task) => openIn("folder", task))}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>{t("panel.openFolder")}</button>
      <button type="button" role="menuitem" onclick={() => pick((task) => openIn("code", task))}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5" /></svg>{t("panel.vscode")}</button>
      {#if taskMenu.task.agent !== "shell"}
        <button type="button" role="menuitem" onclick={() => pick((task) => (linksOf = task))}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M10 14a4 4 0 0 0 6 0l3-3a4 4 0 0 0-6-6l-1 1M14 10a4 4 0 0 0-6 0l-3 3a4 4 0 0 0 6 6l1-1" /></svg>{t("link.menu")}</button>
      {/if}
      <div class="menu-sep"></div>
      <button type="button" role="menuitem" onclick={() => pick((task, at) => (renaming = { id: at, value: taskName(task) }))}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 20h4L19 9l-4-4L4 16zM13 7l4 4" /></svg>{t("side.rename")}</button>
    {/if}
    <button type="button" role="menuitem" onclick={() => pick((task) => removeTask(task))}><svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13" /></svg>{t("side.deleteTask")}</button>
  </div>
{/if}
{#if voice.phase === "offer" || voice.phase === "downloading"}
  <div class="voice-pop" role="dialog" aria-label={t("voice.offerTitle")} style:top="{voicePop.top}px" style:right="{voicePop.right}px">
    <strong>{t("voice.offerTitle")}</strong>
    <p>{t("voice.offerBody")}</p>
    <div class="voice-opts" role="radiogroup">
      <button type="button" role="radio" aria-checked={voice.pick === "balanced"} class:on={voice.pick === "balanced"} disabled={voice.phase === "downloading"} onclick={() => (voice.pick = "balanced")}>
        <span>{t("voice.balanced")}</span><span class="muted">190 MB</span>
      </button>
      <button type="button" role="radio" aria-checked={voice.pick === "light"} class:on={voice.pick === "light"} disabled={voice.phase === "downloading"} onclick={() => (voice.pick = "light")}>
        <span>{t("voice.light")}</span><span class="muted">60 MB</span>
      </button>
    </div>
    {#if voice.phase === "downloading"}
      <div class="voice-bar"><i style="width:{voice.total ? (voice.got / voice.total) * 100 : 0}%"></i></div>
      <p class="muted small">{t("voice.downloading", { got: Math.round(voice.got / 1e6), total: Math.round((voice.total || 1) / 1e6) })}</p>
    {:else}
      <div class="voice-row">
        <button type="button" class="btn ghost" onclick={() => (voice.phase = "idle")}>{t("voice.notNow")}</button>
        <button type="button" class="btn primary" onclick={downloadVoice}>{t("voice.download")}</button>
      </div>
    {/if}
  </div>
{/if}
{#if diffView}
  <DiffModal title={diffView.title} diff={diffView.diff} file={diffView.file} onClose={() => (diffView = null)} />
{/if}
{#if showPalette}
  <CommandPalette items={paletteItems} onClose={() => (showPalette = false)} />
{/if}

{#if showSettings}
  <SettingsDialog onClose={() => (showSettings = false)} onSaved={(m, bad) => say(m, bad)} />
{/if}

<style>
  .shell {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .titlebar {
    height: 46px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 16px;
    padding-left: 14px;
    border-bottom: 1px solid var(--line);
    background: var(--panel);
  }
  .where {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .where button {
    border: 0;
    background: transparent;
    font: inherit;
    cursor: pointer;
  }
  .where .brand {
    display: flex;
    align-items: center;
    gap: 9px;
    padding: 4px 6px;
    color: var(--text);
    font-weight: 650;
    font-size: 14px;
    letter-spacing: -0.01em;
  }
  .where .crumb {
    padding: 4px 6px;
    border-radius: 6px;
    color: var(--text-2);
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .where button.crumb:hover {
    background: var(--raised);
    color: var(--text);
  }
  .where .crumb[aria-current] {
    color: var(--text);
    font-weight: 600;
  }
  .crumb-sep {
    color: var(--muted);
  }
  /* A terminal and its plan: two sides of the same task. */
  .ways {
    display: flex;
    flex-shrink: 0;
    gap: 2px;
    padding: 2px;
    border: 1px solid var(--line-2);
    border-radius: 8px;
    background: var(--raised);
  }
  .where .ways button {
    height: 24px;
    padding: 0 10px;
    border-radius: 6px;
    color: var(--muted);
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
  }
  .where .ways button:hover {
    color: var(--text);
  }
  .where .ways button.waits {
    color: var(--amber);
  }
  .where .ways button[aria-pressed="true"] {
    background: #262b33;
    color: var(--text);
    box-shadow: 0 0 0 1px var(--line-2) inset;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }

  /* ---------- Board ---------- */
  .center.lanes {
    position: relative;
    background: var(--bg);
  }
  .lanes-area {
    position: absolute;
    inset: 0;
  }
  /* The terminals keep running behind the board. */
  .stage.is-board {
    display: none;
  }
  .drag {
    flex: 1;
    height: 100%;
    display: flex;
    align-items: center;
    min-width: 0;
  }
  .gear {
    width: 32px;
    height: 32px;
  }
  .winctl {
    display: flex;
    height: 100%;
  }
  .winctl button {
    width: 46px;
    border: 0;
    background: transparent;
    color: var(--muted);
    transition: background-color 120ms var(--ease);
  }
  .winctl button:hover {
    background: var(--raised);
    color: var(--text);
  }
  .winctl .close:hover {
    background: #c42b1c;
    color: #fff;
  }
  .body {
    flex: 1;
    display: flex;
    min-height: 0;
  }
  .sidebar {
    width: var(--side-w, 272px);
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    border-right: 1px solid var(--line);
    background: var(--panel);
    overflow: hidden;
    transition:
      width 220ms var(--ease),
      border-color 220ms var(--ease);
  }
  .sidebar > :global(*) {
    min-width: var(--side-w, 272px);
  }
  .sidebar.closed {
    width: 0;
    border-right-color: transparent;
  }
  /* The sidebar's right edge: dragged to make it wider or narrower. No width of its own. */
  .side-grip {
    position: relative;
    width: 0;
    flex-shrink: 0;
    z-index: 6;
    cursor: col-resize;
    touch-action: none;
  }
  .side-grip::before {
    content: "";
    position: absolute;
    top: 0;
    bottom: 0;
    left: -5px;
    width: 9px;
  }
  .side-grip::after {
    content: "";
    position: absolute;
    top: 0;
    bottom: 0;
    left: -1px;
    width: 1px;
    background: transparent;
    transition: background-color 140ms var(--ease);
  }
  .side-grip:hover::after {
    background: var(--line-2);
    transition-delay: 250ms;
  }
  .side-grip:focus-visible::after,
  .body.side-resizing .side-grip::after {
    background: var(--mint);
    transition-delay: 0s;
  }
  .side-grip:focus-visible {
    outline: none;
  }
  .body.side-resizing {
    cursor: col-resize;
    user-select: none;
  }
  .body.side-resizing .sidebar {
    transition: none;
  }
  .body.side-resizing .center {
    pointer-events: none;
  }
  .side-toggle {
    margin-right: -6px;
    color: var(--muted);
  }
  .side-fill {
    opacity: 0;
    transition: opacity 160ms var(--ease);
  }
  .side-fill.on {
    opacity: 0.55;
  }
  .search-pill {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 30px;
    width: 300px;
    max-width: 30vw;
    min-width: 150px;
    padding: 0 6px 0 10px;
    border: 1px solid var(--line);
    border-radius: 8px;
    background: var(--bg);
    color: var(--muted);
    font-size: 12.5px;
    cursor: pointer;
    transition:
      border-color 120ms var(--ease),
      color 120ms var(--ease);
  }
  .search-pill:hover {
    border-color: var(--line-2);
    color: var(--text-2);
  }
  .search-pill span {
    flex: 1;
    text-align: left;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .search-pill kbd {
    padding: 2px 6px;
    border: 1px solid var(--line-2);
    border-radius: 5px;
    background: var(--panel);
    font: 500 10.5px/1.3 var(--mono);
    color: var(--muted);
    white-space: nowrap;
  }
  .panel-toggle {
    margin-right: -10px;
  }
  .err-text {
    overflow-wrap: anywhere;
    display: -webkit-box;
    -webkit-line-clamp: 6;
    line-clamp: 6;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .project-del {
    opacity: 0;
    transition: opacity 120ms var(--ease);
  }
  .project-row:hover .project-del,
  .project-del:focus-visible {
    opacity: 1;
  }
  .side-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 14px 12px 8px 16px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--muted);
  }
  /* Voice: the button in the tab strip, and the offer to download the model. */
  .voice-wrap {
    position: relative;
    margin-right: 6px;
  }
  .voice-btn {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    height: 28px;
    padding: 0 10px 0 9px;
    border: 1px solid var(--line-2);
    border-radius: 8px;
    background: var(--raised);
    color: var(--text-2);
    font-size: 12px;
    font-weight: 500;
    white-space: nowrap;
    transition:
      background-color 120ms var(--ease),
      border-color 120ms var(--ease),
      color 120ms var(--ease);
  }
  .voice-btn:hover:not(:disabled) {
    color: var(--text);
    border-color: #3a414c;
  }
  .voice-btn.rec {
    border-color: #5a2a2a;
    background: #2a1616;
    color: #ffb4b4;
  }
  .voice-btn.busy {
    border-color: #2c4a3b;
    background: var(--mint-bg);
    color: var(--mint);
  }
  .voice-btn:disabled:not(.busy) {
    opacity: 0.45;
  }
  .voice-btn .spin {
    width: 12px;
    height: 12px;
  }
  .rec-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #ff5d5d;
    box-shadow: 0 0 0 4px rgba(255, 93, 93, 0.18);
    animation: rec-pulse 1.4s ease-in-out infinite;
  }
  @keyframes rec-pulse {
    50% {
      box-shadow: 0 0 0 6px rgba(255, 93, 93, 0.08);
    }
  }
  @media (prefers-reduced-motion: reduce) {
    .rec-dot {
      animation: none;
    }
  }
  .wave {
    display: inline-flex;
    align-items: center;
    gap: 2px;
    height: 14px;
  }
  .wave i {
    width: 2px;
    border-radius: 2px;
    background: #ff8a8a;
    transition: height 90ms linear;
  }
  .voice-pop {
    position: fixed;
    z-index: 40;
    width: 330px;
    padding: 14px 16px;
    border: 1px solid var(--line-2);
    border-radius: 12px;
    background: var(--panel-2);
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.55);
    font-size: 13px;
    line-height: 1.5;
    color: var(--text-2);
    white-space: normal;
  }
  .voice-pop strong {
    display: block;
    margin-bottom: 4px;
    color: var(--text);
    font-weight: 600;
  }
  .voice-pop p {
    margin: 0;
  }
  .voice-opts {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin-top: 10px;
  }
  .voice-opts button {
    display: flex;
    justify-content: space-between;
    padding: 7px 10px;
    border: 1px solid var(--line-2);
    border-radius: 8px;
    background: none;
    color: var(--text-2);
    font-size: 12.5px;
    text-align: left;
  }
  .voice-opts button.on {
    border-color: var(--mint);
    background: var(--mint-bg);
    color: var(--text);
  }
  .voice-row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 12px;
  }
  .voice-bar {
    height: 4px;
    margin-top: 12px;
    border-radius: 2px;
    background: var(--line-2);
    overflow: hidden;
  }
  .voice-bar i {
    display: block;
    height: 100%;
    background: var(--mint);
    transition: width 160ms linear;
  }
  /* The filter under PROJECTS: all, active (working or waiting), waiting for you. */
  .side-filter-wrap {
    padding: 0 12px 10px;
  }
  .side-filter {
    display: flex;
    gap: 2px;
    padding: 3px;
    border: 1px solid var(--line-2);
    border-radius: 9px;
    background: var(--raised);
  }
  .side-filter button {
    flex: 1 1 auto;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 5px;
    height: 26px;
    padding: 0 7px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--muted);
    font-size: 11.5px;
    font-weight: 500;
    white-space: nowrap;
    transition:
      background-color 120ms var(--ease),
      color 120ms var(--ease);
  }
  .side-filter button:hover:not(.on) {
    color: var(--text-2);
  }
  .side-filter button.on {
    background: #262b33;
    color: var(--text);
    box-shadow: 0 0 0 1px var(--line-2) inset;
  }
  .side-filter button:focus-visible {
    outline-offset: -2px;
  }
  .fdot {
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex-shrink: 0;
  }
  .fdot.working,
  .pc.working i {
    background: var(--mint);
  }
  .fdot.waiting,
  .pc.waiting i {
    background: var(--amber);
  }
  .fnum {
    font-size: 11px;
    font-weight: 600;
    color: var(--text);
    font-variant-numeric: tabular-nums;
  }
  /* Beside a project's name: tasks working, tasks waiting for you. */
  .proj-counts {
    display: inline-flex;
    align-items: center;
    gap: 7px;
    margin-left: 2px;
    flex-shrink: 0;
    font-size: 11px;
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  .pc {
    display: inline-flex;
    align-items: center;
    gap: 4px;
  }
  .pc i {
    width: 7px;
    height: 7px;
    border-radius: 50%;
  }
  .pc.working {
    color: var(--mint);
  }
  .pc.working i {
    box-shadow: 0 0 0 3px rgba(125, 211, 168, 0.16);
  }
  .pc.waiting {
    color: var(--amber);
  }
  .pc.waiting i {
    box-shadow: 0 0 0 3px rgba(242, 182, 97, 0.18);
  }
  .bar-link {
    padding: 0;
    border: 0;
    background: none;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }
  .bar-link:hover {
    text-decoration: underline;
    text-underline-offset: 3px;
  }
  .side-head-btns {
    display: flex;
    align-items: center;
    gap: 2px;
  }
  .projects {
    flex: 1;
    overflow-y: auto;
    padding: 0 8px;
  }
  /* The list scrolls, so a focus ring drawn outside a row would be cut at its edges: here it
     goes inside. */
  .projects :focus-visible {
    outline-offset: -2px;
  }
  .empty-side {
    margin: 4px 8px;
    color: var(--muted);
    line-height: 1.55;
  }
  .project {
    margin-bottom: 6px;
  }
  .project-row {
    display: flex;
    align-items: center;
    gap: 6px;
    padding-right: 2px;
  }
  .project-open {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 6px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    text-align: left;
    transition: background-color 120ms var(--ease);
  }
  .project-open:hover {
    background: var(--raised);
  }
  .project-open.on {
    background: var(--raised);
  }
  .fold > svg {
    color: var(--muted);
    transition: transform 200ms var(--ease);
    flex-shrink: 0;
  }
  .fold > svg.closed {
    transform: rotate(-90deg);
  }
  .pname {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .loc {
    font-size: 10px;
    font-weight: 600;
    padding: 2px 6px;
    border-radius: 4px;
    background: var(--blue-bg);
    color: var(--blue-text);
    flex-shrink: 0;
  }
  .loc.wsl {
    background: var(--mint-bg);
    color: var(--mint);
  }
  .loc.plain {
    background: #26221a;
    color: var(--amber);
  }
  .repos-ico {
    display: inline-flex;
    flex-shrink: 0;
    color: var(--muted);
  }
  .icon-btn.small {
    width: 24px;
    height: 24px;
  }
  .tasks {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding-left: 12px;
  }
  .task {
    position: relative;
    display: flex;
    align-items: flex-start;
    border-radius: 9px;
    border: 1px solid transparent;
    transition:
      background-color 140ms var(--ease),
      border-color 140ms var(--ease);
  }
  .task:hover {
    background: #181b21;
  }
  .task.selected {
    background: #1e2228;
    border-color: var(--line-2);
  }
  .side-prompt {
    width: 8px;
    margin: 3px 0 0 -3px;
    flex-shrink: 0;
  }
  .task-main {
    flex: 1;
    min-width: 0;
    display: flex;
    gap: 10px;
    padding: 8px 4px 8px 10px;
    border: 0;
    background: transparent;
    text-align: left;
  }
  .task-main .dot {
    margin-top: 5px;
  }
  .task-text {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .task-title {
    font-weight: 500;
    line-height: 1.35;
    overflow-wrap: anywhere;
  }
  .task-main:has(.task-rename) .task-text {
    flex: 1;
  }
  /* The field sits exactly where the name was, so nothing in the list moves. */
  .task-rename {
    width: calc(100% + 7px);
    min-width: 0;
    margin: -2px 0 -2px -7px;
    font: inherit;
    font-weight: 500;
    line-height: 1.35;
    padding: 1px 6px;
    border: 1px solid var(--mint);
    border-radius: 5px;
    background: var(--bg);
    color: var(--text);
    outline: none;
  }
  .task-sub {
    font-size: 12px;
    color: var(--muted);
  }
  .task-sub.waits {
    color: var(--amber);
  }
  .task-del {
    margin: 6px 4px 0 0;
    opacity: 0;
    transition: opacity 120ms var(--ease);
  }
  .task:hover .task-del,
  .task-del:focus-visible {
    opacity: 1;
  }
  .no-tasks {
    padding: 6px 10px 10px;
    font-size: 12px;
    color: var(--muted);
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--mint);
    font-size: 12px;
  }
  .side-foot {
    padding: 12px;
  }
  .new-task {
    width: 100%;
    height: 40px;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    border: 1px dashed #3a414c;
    border-radius: 9px;
    background: transparent;
    transition:
      border-color 140ms var(--ease),
      background-color 140ms var(--ease);
  }
  .new-task:hover:not(:disabled) {
    border-color: var(--mint);
    background: #14201a;
  }
  .keys {
    display: inline-flex;
    gap: 3px;
    margin-left: 4px;
  }
  .keys kbd {
    min-width: 18px;
    height: 18px;
    padding: 0 4px;
    font-size: 10px;
  }
  .center {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    background: var(--term);
  }
  .tabstrip {
    height: 40px;
    flex-shrink: 0;
    display: flex;
    align-items: flex-end;
    gap: 2px;
    padding: 0 8px;
    border-bottom: 1px solid var(--line);
    background: var(--panel);
    overflow-x: auto;
    overflow-y: hidden;
  }
  .tabstrip > .icon-btn {
    margin-bottom: 4px;
    flex-shrink: 0;
  }
  /* Stays at the strip's right end; tabs scrolling under it fade out instead of showing through. */
  .strip-end {
    position: sticky;
    right: -8px;
    margin: 0 -8px 0 auto;
    align-self: stretch;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    padding: 0 8px 0 16px;
    background: linear-gradient(90deg, transparent, var(--panel) 14px);
  }
  .split-btn.on {
    color: var(--text);
    background: var(--raised);
  }
  .split-btn:disabled {
    opacity: 0.4;
    pointer-events: none;
  }
  .tab.active.half .tab-btn {
    color: var(--muted);
  }
  .tab-side {
    display: inline-flex;
    color: var(--muted);
    margin-right: 2px;
  }
  .tab.active:not(.half) .tab-side {
    color: var(--text-2);
  }
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip-path: inset(50%);
    white-space: nowrap;
  }
  .tab {
    height: 34px;
    display: flex;
    align-items: center;
    max-width: 280px;
    flex-shrink: 0;
    border: 1px solid transparent;
    border-bottom: 0;
    border-radius: 9px 9px 0 0;
    transition: background-color 140ms var(--ease);
  }
  .tab:hover:not(.active) {
    background: #16191e;
  }
  .tab.active {
    background: var(--term);
    border-color: var(--line);
  }
  .tab-btn {
    min-width: 0;
    height: 100%;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 4px 0 12px;
    border: 0;
    background: transparent;
    color: var(--muted);
    font-size: 12px;
  }
  .tab.active .tab-btn {
    color: var(--text);
  }
  .tab-title {
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .tab-title.dead {
    text-decoration: line-through;
    opacity: 0.7;
  }
  .prompt-ico {
    font-size: 11px;
    color: var(--muted);
  }
  .md-ico {
    font-size: 9px;
    font-weight: 700;
    line-height: 1;
    color: var(--blue-text);
    border: 1px solid #33445f;
    border-radius: 4px;
    padding: 2px 3px;
    flex-shrink: 0;
  }
  .tab-btn.renaming {
    cursor: default;
  }
  .tab-rename {
    width: 130px;
    font-size: 12px;
    padding: 2px 6px;
    border: 1px solid var(--mint);
    border-radius: 5px;
    background: var(--bg);
    color: var(--text);
    outline: none;
  }
  .new-btn.open {
    background: var(--raised);
    color: var(--text);
  }
  .new-menu {
    position: fixed;
    z-index: 40;
    width: 300px;
    max-height: min(420px, 70vh);
    overflow-y: auto;
    padding: 6px;
    border: 1px solid var(--line-2);
    border-radius: 12px;
    background: var(--panel-2);
    box-shadow: 0 20px 50px rgba(0, 0, 0, 0.55);
  }
  .task-menu {
    width: 230px;
  }
  .new-menu button {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    padding: 8px 10px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--text-2);
    font: 13px var(--ui-font);
    text-align: left;
    cursor: pointer;
  }
  .new-menu button:hover,
  .new-menu button:focus-visible {
    background: var(--raised);
    color: var(--text);
    outline: none;
  }
  .new-menu button > :first-child {
    width: 22px;
    text-align: center;
    flex-shrink: 0;
    color: var(--muted);
  }
  .new-menu button > .md-ico:first-child {
    width: auto;
    margin: 0 2px;
    color: var(--blue-text);
  }
  .new-menu kbd {
    margin-left: auto;
    font-size: 10.5px;
    color: var(--muted);
    border: 1px solid var(--line-2);
    border-radius: 5px;
    padding: 1px 5px;
  }
  .menu-name {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .menu-sep {
    height: 1px;
    margin: 5px 4px;
    background: var(--line);
  }
  .menu-head {
    padding: 6px 10px 4px;
    font-size: 11px;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .menu-empty {
    margin: 4px 10px 8px;
    font-size: 12.5px;
    color: var(--muted);
  }
  .tab-x {
    width: 22px;
    height: 22px;
    margin-right: 6px;
    flex-shrink: 0;
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--muted);
    transition: background-color 120ms var(--ease);
  }
  .tab-x:hover {
    background: var(--raised);
    color: var(--text);
  }
  .tab .tab-x {
    opacity: 0;
    transition:
      opacity 140ms var(--ease),
      background-color 120ms var(--ease);
  }
  .tab:hover .tab-x,
  .tab.active .tab-x,
  .tab .tab-x:focus-visible {
    opacity: 1;
  }
  .dot {
    transition:
      background-color 240ms var(--ease),
      border-color 240ms var(--ease);
  }
  .taskbar {
    flex-shrink: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 16px;
    padding: 8px 16px;
    border-bottom: 1px solid #1a1d23;
    font-size: 12px;
    color: var(--muted);
    user-select: text;
  }
  .taskbar span {
    white-space: nowrap;
  }
  .hl {
    color: var(--text);
  }

  /* ---------- Stage: the terminal panes ---------- */
  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
  .layer {
    position: absolute;
    inset: 0;
  }
  .pane {
    position: absolute;
    left: 0;
    top: 0;
    width: 100%;
    height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--term);
    visibility: hidden;
    opacity: 0;
  }
  .pane.active {
    visibility: visible;
    opacity: 1;
  }
  .card-head {
    display: none;
  }
  /* ---------- Tabs split in two ---------- */
  .stage.is-split {
    background: var(--line);
  }
  .stage.is-split .pane.active {
    overflow: hidden;
    container-type: inline-size;
  }
  .stage.is-split .pane.active .card-head {
    height: 32px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 2px 0 14px;
    border-bottom: 1px solid #1a1d23;
    background: var(--panel);
    color: var(--muted);
    font-size: 12px;
    transition: color 140ms var(--ease);
  }
  .stage.is-split .pane.active .card-head .tab-x {
    margin-right: 4px;
  }
  .stage.is-split .pane.focused .card-head {
    color: var(--text);
    box-shadow: inset 0 2px 0 var(--mint);
  }
  /* A narrow half drops the status words: its dot still shows the status. */
  @container (max-width: 340px) {
    .stage.is-split .card-sub {
      display: none;
    }
  }
  /* The hit area leans right: the left terminal's scrollbar sits just left of the line. */
  .splitter {
    position: absolute;
    top: 0;
    bottom: 0;
    width: 8px;
    margin-left: -1px;
    z-index: 4;
    cursor: col-resize;
    touch-action: none;
  }
  .splitter::after {
    content: "";
    position: absolute;
    top: 0;
    bottom: 0;
    left: 0.5px;
    width: 1px;
    background: transparent;
    transition: background-color 140ms var(--ease);
  }
  .splitter:hover::after {
    background: var(--line-2);
    transition-delay: 250ms;
  }
  .splitter:focus-visible::after,
  .stage.split-dragging .splitter::after {
    background: var(--mint);
    transition-delay: 0s;
  }
  .splitter:focus-visible {
    outline: none;
  }
  .stage.split-dragging {
    cursor: col-resize;
    user-select: none;
  }
  .stage.split-dragging .pane {
    pointer-events: none;
  }
  .card-title {
    font-weight: 600;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
  }
  .card-sub {
    margin-left: auto;
    color: var(--muted);
    font-size: 11px;
    white-space: nowrap;
  }
  .pane-body {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .who {
    padding: 1px 6px;
    border-radius: 5px;
    background: var(--mint-bg);
    color: var(--mint);
    font-size: 10.5px;
    white-space: nowrap;
  }
  .lead-badge {
    padding: 1px 7px;
    border-radius: 999px;
    background: var(--mint);
    color: var(--mint-ink);
    font-size: 10px;
    font-weight: 650;
    white-space: nowrap;
  }

  /* ---------- Welcome ---------- */
  .strip-empty {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 14px;
    color: var(--muted);
    font-size: 13px;
  }
  .strip-empty p {
    margin: 0;
  }
  .strip-empty-row {
    display: flex;
    gap: 8px;
  }
  .welcome {
    position: absolute;
    inset: 0;
    z-index: 5;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 8vh 24px 90px;
    text-align: center;
  }
  .welcome-logo {
    width: 72px;
    height: 72px;
    display: grid;
    place-items: center;
    margin-bottom: 18px;
    border-radius: 18px;
    background: var(--panel-2);
    border: 1px solid var(--line-2);
  }
  .welcome h1 {
    margin: 0 0 10px;
    font-size: 26px;
    font-weight: 650;
    letter-spacing: -0.02em;
  }
  .welcome-sub {
    max-width: 520px;
    margin: 0 0 28px;
    color: var(--muted);
    font-size: 14px;
    line-height: 1.6;
  }
  .steps {
    width: 100%;
    max-width: 560px;
    margin: 0 0 28px;
    padding: 0;
    list-style: none;
    display: flex;
    flex-direction: column;
    gap: 10px;
    text-align: left;
  }
  .steps li {
    display: flex;
    align-items: center;
    gap: 14px;
    padding: 14px 16px;
    border: 1px solid var(--line-2);
    border-radius: 12px;
    background: var(--panel);
    transition: opacity 200ms var(--ease);
  }
  .steps li.dim {
    opacity: 0.55;
  }
  .steps li > div {
    flex: 1;
    min-width: 0;
  }
  .steps strong {
    font-size: 14px;
    font-weight: 600;
  }
  .steps p {
    margin: 2px 0 0;
    color: var(--muted);
    font-size: 12.5px;
  }
  .num {
    width: 28px;
    height: 28px;
    flex-shrink: 0;
    display: grid;
    place-items: center;
    border-radius: 50%;
    background: var(--raised);
    border: 1px solid var(--line-2);
    font-weight: 700;
    font-size: 12px;
  }
  .steps li.done .num {
    background: var(--mint);
    border-color: var(--mint);
    color: var(--mint-ink);
  }
  .done-tag {
    color: var(--mint);
    font-size: 12px;
    font-weight: 600;
  }
  .steps .btn {
    height: 36px;
    flex-shrink: 0;
  }
  .shortcuts {
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    align-items: center;
    gap: 10px 18px;
    color: var(--muted);
    font-size: 12px;
  }
  .sc-title {
    width: 100%;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .sc {
    display: inline-flex;
    align-items: center;
    gap: 8px;
  }
  .sc .keys {
    margin: 0;
  }

  /* ---------- Right panel ---------- */
  .panel {
    /* Wider on a big screen, where paths and repository names fit on one line. */
    width: clamp(320px, 24vw, 440px);
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    border-left: 1px solid var(--line);
    background: var(--panel);
    overflow: hidden;
  }
  .p-head {
    display: flex;
    align-items: center;
    gap: 9px;
    flex-shrink: 0;
    /* As tall as the tab strip beside it. */
    height: 40px;
    padding: 0 10px 0 16px;
    white-space: nowrap;
  }
  .p-head h2 {
    margin: 0;
    font-size: 13.5px;
    font-weight: 600;
  }
  .p-sum {
    font-size: 12px;
  }
  .p-tools {
    display: flex;
    gap: 2px;
    margin-left: auto;
  }
  /* Only the files scroll: delivering the task is always in sight. */
  .p-body {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    padding: 6px 0 12px;
  }
  .p-body > p {
    padding: 0 16px;
  }
  .p-foot {
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 11px;
    padding: 12px 16px 14px;
    border-top: 1px solid var(--line);
    background: var(--bg);
  }
  .p-meta {
    display: flex;
    align-items: center;
    gap: 7px;
    font-size: 12px;
    color: var(--muted);
  }
  .p-meta svg {
    flex-shrink: 0;
  }
  .p-meta .clip {
    user-select: text;
  }
  .p-port {
    margin-left: auto;
  }
  .deliver {
    display: flex;
    gap: 1px;
  }
  .go {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 8px;
    height: 36px;
    padding: 0 12px;
    border: 0;
    border-radius: 9px;
    background: var(--mint);
    color: var(--mint-ink);
    font-weight: 600;
    transition: background-color 120ms var(--ease);
  }
  .go svg {
    flex-shrink: 0;
  }
  .go:hover:not(:disabled) {
    background: #92dfb9;
  }
  .go:disabled {
    opacity: 0.6;
  }
  .go:not(:last-child) {
    border-radius: 9px 0 0 9px;
  }
  .go.more-btn {
    flex: 0 0 36px;
    padding: 0;
    border-radius: 0 9px 9px 0;
  }
  .deliver.quiet .go {
    background: var(--raised);
    color: var(--text-2);
  }
  .deliver.quiet .go:hover:not(:disabled) {
    background: var(--line);
    color: var(--text);
  }
  .wait-note {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 9px;
    height: 40px;
    padding: 0 16px;
    border: 0;
    border-top: 1px solid var(--line);
    background: transparent;
    color: var(--text-2);
    text-align: left;
  }
  .wait-note:hover {
    background: var(--raised);
  }
  .wait-open {
    margin-left: auto;
    color: var(--amber);
    font-weight: 550;
  }
  .muted {
    color: var(--muted);
  }
  .small {
    font-size: 12px;
    line-height: 1.55;
    margin: 0;
  }
  .files {
    display: flex;
    flex-direction: column;
    font-size: 12px;
  }
  .file {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    flex-shrink: 0;
    height: 28px;
    padding: 0 16px;
    border: 0;
    background: transparent;
    font: inherit;
    text-align: left;
  }
  .file:hover {
    background: var(--raised);
  }
  .file:focus-visible,
  .wait-note:focus-visible {
    outline: 1.5px solid var(--mint);
    outline-offset: -2px;
  }
  .more-files {
    padding: 6px 16px 0;
  }
  /* A folder of repositories: each repository's files under its own name. */
  .repo-head {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 10px;
    padding: 0 16px 4px;
    color: var(--text);
    font-weight: 600;
  }
  .repo-head:first-child {
    margin-top: 2px;
  }
  .repo-head svg {
    color: var(--muted);
    flex-shrink: 0;
  }
  .repo-name {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .file.in-repo {
    padding-left: 34px;
  }
  /* The file's name stays whole; its folder gives way first. */
  .fpath {
    display: flex;
    gap: 8px;
    min-width: 0;
    white-space: nowrap;
  }
  .fdir {
    flex: 0 1000 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    color: var(--muted);
  }
  .fname {
    flex: none;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .file > :last-child {
    flex-shrink: 0;
  }
  .add {
    color: var(--mint);
  }
  .del {
    color: var(--red);
  }
  .btn.ico {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    height: 36px;
    white-space: nowrap;
  }
  .clip {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .spin {
    width: 12px;
    height: 12px;
    border: 2px solid currentColor;
    border-right-color: transparent;
    border-radius: 50%;
    animation: spin 700ms linear infinite;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  .btn.amber {
    border: 0;
    background: linear-gradient(180deg, #f6c47e 0%, #efb15a 100%);
    color: var(--amber-ink);
    font-weight: 600;
    box-shadow:
      inset 0 1px 0 rgba(255, 255, 255, 0.35),
      0 1px 2px rgba(0, 0, 0, 0.35);
  }
  .btn.amber:hover {
    background: linear-gradient(180deg, #f8cd90 0%, #f2ba6a 100%);
  }
  .statusbar {
    height: 28px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 20px;
    padding: 0 16px;
    border-top: 1px solid var(--line);
    background: var(--panel);
    font-size: 11px;
    color: var(--muted);
  }
  .ok {
    color: var(--mint);
  }
  .warn {
    color: var(--amber);
  }
  .mem {
    margin-left: auto;
  }
  .usage {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    gap: 12px;
    cursor: default;
  }
  .usage + .mem {
    margin-left: 0;
  }
  .u-name {
    color: var(--text-2);
  }
  .u-item {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    font-variant-numeric: tabular-nums;
  }
  .u-bar {
    width: 34px;
    height: 4px;
    border-radius: 4px;
    background: var(--line-2);
    overflow: hidden;
  }
  .u-bar b {
    display: block;
    height: 100%;
    border-radius: 4px;
    background: var(--mint);
  }
  .u-item.warn {
    color: var(--amber);
  }
  .u-item.warn .u-bar b {
    background: var(--amber);
  }
  .u-item.bad {
    color: var(--red);
  }
  .u-item.bad .u-bar b {
    background: var(--red);
  }
  /* The base moved on: one line, in the panel and in the lanes' drawer. */
  .base-note {
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 9px;
    height: 40px;
    padding: 0 10px 0 16px;
    border-block: 1px solid var(--line);
    background: var(--panel);
    color: var(--text-2);
  }
  .base-note > svg {
    flex-shrink: 0;
    color: var(--blue-text);
  }
  .base-pull {
    display: flex;
    align-items: center;
    gap: 7px;
    margin-left: auto;
    height: 28px;
    padding: 0 8px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--mint);
    font-weight: 550;
  }
  .base-pull:hover:not(:disabled) {
    background: var(--raised);
  }
  .base-note .more-btn {
    margin-left: -6px;
  }
  .update {
    position: fixed;
    right: 18px;
    bottom: 42px;
    z-index: 70;
    width: 440px;
    max-width: calc(100vw - 36px);
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px 16px 14px;
    border: 1px solid var(--line-2);
    border-radius: 16px;
    background: rgba(22, 25, 30, 0.97);
    backdrop-filter: blur(12px);
    box-shadow: 0 18px 44px rgba(0, 0, 0, 0.55);
  }
  .upd-head {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .upd-icon {
    width: 40px;
    height: 40px;
    flex-shrink: 0;
    display: grid;
    place-items: center;
    border-radius: 11px;
    background: var(--panel);
    border: 1px solid var(--line-2);
  }
  .upd-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 12px;
    color: var(--muted);
  }
  .upd-text strong {
    color: var(--text);
    font-size: 14px;
    font-weight: 600;
  }
  .upd-close {
    align-self: flex-start;
    display: grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: 0;
    border-radius: 8px;
    background: none;
    color: var(--muted);
  }
  .upd-close:hover {
    background: var(--raised);
    color: var(--text);
  }
  .upd-notes {
    margin: 0;
    padding: 12px 14px 12px 30px;
    max-height: min(240px, 40vh);
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 7px;
    border-radius: 10px;
    background: var(--panel);
    color: var(--text-2);
    font-size: 12.5px;
    line-height: 1.5;
    user-select: text;
  }
  .upd-notes li::marker {
    color: var(--mint);
  }
  .upd-err {
    margin-right: auto;
    color: var(--red);
    font-size: 12px;
  }
  .upd-progress {
    display: flex;
    flex-direction: column;
    gap: 8px;
    font-size: 12px;
    color: var(--muted);
  }
  .upd-bar {
    height: 4px;
    border-radius: 2px;
    background: #2a2f37;
    overflow: hidden;
  }
  .upd-bar i {
    display: block;
    height: 100%;
    background: var(--mint);
    transition: width 200ms var(--ease);
  }
  .upd-actions {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    gap: 8px;
  }
  .upd-actions .btn {
    height: 34px;
    padding: 0 16px;
  }
  .toast {
    position: fixed;
    left: 50%;
    bottom: 44px;
    transform: translateX(-50%);
    max-width: 640px;
    padding: 10px 16px;
    border: 1px solid var(--line-2);
    border-radius: 12px;
    background: rgba(22, 25, 30, 0.95);
    backdrop-filter: blur(10px);
    box-shadow: 0 14px 34px rgba(0, 0, 0, 0.5);
    font-size: 12.5px;
    line-height: 1.5;
    z-index: 1001;
    user-select: text;
    /* A long address or path in a message wraps instead of running out of the box. */
    overflow-wrap: anywhere;
  }
  .toast.bad {
    border-color: #5a2a26;
    color: #f6c1bc;
  }
</style>
