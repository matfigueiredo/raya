<script lang="ts">
  import { onMount } from "svelte";
  import { fly, fade } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { ask } from "@tauri-apps/plugin-dialog";
  import type { Channel } from "@tauri-apps/api/core";
  import TerminalView from "./lib/Terminal.svelte";
  import NewTaskDialog from "./lib/NewTaskDialog.svelte";
  import AddProjectDialog from "./lib/AddProjectDialog.svelte";
  import DiffModal from "./lib/DiffModal.svelte";
  import SettingsDialog from "./lib/SettingsDialog.svelte";
  import CommandPalette, { type PaletteItem } from "./lib/CommandPalette.svelte";
  import { api, agentLabel, errorText, locationLabel, type FileChange, type Project, type Status, type Task } from "./lib/api";
  import { isPreview } from "./lib/preview";
  import { i18n, t } from "./lib/i18n.svelte";
  import { loadSettings } from "./lib/settings.svelte";
  import { tip } from "./lib/tip";
  import { updater, initUpdater, installUpdate, checkForUpdate } from "./lib/updater.svelte";

  interface Tab {
    id: string;
    kind: "agent" | "shell";
    taskId: string | null;
    projectId: string;
    title: string;
    alive: boolean;
    start: (cols: number, rows: number, ch: Channel<unknown>) => Promise<void>;
  }
  interface Box {
    x: number;
    y: number;
    w: number;
    h: number;
  }
  interface Note extends Box {
    id: string;
    text: string;
  }
  interface Preview extends Box {
    id: string;
    port: number;
    nonce: number;
  }

  const win = getCurrentWindow();
  const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
  const d = (ms: number) => (reduce ? 0 : ms);

  let projects = $state<Project[]>([]);
  let tasks = $state<Task[]>([]);
  let statuses = $state<Record<string, Status>>({});
  let distros = $state<string[]>([]);
  let collapsed = $state<Record<string, boolean>>({});

  let tabs = $state<Tab[]>([]);
  let activeTabId = $state<string | null>(null);
  let selectedTaskId = $state<string | null>(null);

  let newTaskFor = $state<Project | null>(null);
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
  function toggleSide() {
    sideOpen = !sideOpen;
    try {
      localStorage.setItem(SIDE_KEY, sideOpen ? "open" : "closed");
    } catch {}
  }
  let diffView = $state<{ title: string; diff: string } | null>(null);

  let changes = $state<FileChange[]>([]);
  let changesError = $state("");
  let busyAction = $state("");
  let memory = $state<number | null>(null);
  let toast = $state<{ text: string; bad: boolean; n: number } | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | undefined;
  let termCounter = 0;

  // ---------- Canvas state ----------
  let mode = $state<"tabs" | "canvas">("tabs");
  let switching = $state(false);
  let boxes = $state<Record<string, Box>>({});
  let notes = $state<Note[]>([]);
  let previews = $state<Preview[]>([]);
  let pan = $state({ x: 0, y: 0 });
  let order = $state<string[]>([]);
  let dragging = $state(false);
  /** Width of the canvas area (the window minus the sidebar; the right panel is hidden in canvas mode). */
  const canvasW = () => Math.max(480, innerWidth - (sideOpen ? 272 : 0));

  let en = $derived(i18n.lang === "en");
  let selectedTask = $derived(tasks.find((tk) => tk.id === selectedTaskId) ?? null);
  let selectedProject = $derived(
    selectedTask ? (projects.find((p) => p.id === selectedTask.project_id) ?? null) : (projects[0] ?? null),
  );
  let runningAgents = $derived(tabs.filter((tb) => tb.kind === "agent" && tb.alive).length);
  let waitingCount = $derived(Object.values(statuses).filter((s) => s === "waiting").length);
  let wslDistro = $derived(distros[0] ?? null);
  let totals = $derived(
    changes.reduce((acc, c) => ({ added: acc.added + (c.added ?? 0), removed: acc.removed + (c.removed ?? 0) }), {
      added: 0,
      removed: 0,
    }),
  );

  function say(text: string, bad = false) {
    toast = { text, bad, n: (toast?.n ?? 0) + 1 };
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = null), bad ? 9000 : 4000);
  }

  async function load() {
    const s = await api.getState();
    projects = s.projects;
    tasks = s.tasks;
    statuses = s.statuses;
    distros = s.distros;
    loadSettings(s.settings);
  }

  function statusOf(taskId: string): Status {
    return statuses[taskId] ?? "idle";
  }

  function nextTermId() {
    termCounter += 1;
    return `term-${Date.now().toString(36)}-${termCounter}`;
  }

  // ---------- Canvas layout ----------
  const CANVAS_KEY = "raya.canvas.v1";
  function saveCanvas() {
    try {
      localStorage.setItem(CANVAS_KEY, JSON.stringify({ notes, pan }));
    } catch {
      /* storage off */
    }
  }
  function loadCanvas() {
    try {
      const raw = localStorage.getItem(CANVAS_KEY);
      if (!raw) return;
      const data = JSON.parse(raw);
      notes = Array.isArray(data.notes) ? data.notes : [];
      pan = data.pan ?? { x: 0, y: 0 };
    } catch {
      /* ignore */
    }
  }

  function freeSpot(w: number, h: number): Box {
    const taken = [...Object.values(boxes), ...notes, ...previews];
    const cols = Math.max(1, Math.floor((canvasW() - 32) / (w + 28)));
    for (let i = 0; i < 60; i++) {
      const x = 32 + (i % cols) * (w + 28) - pan.x;
      const y = 32 + Math.floor(i / cols) * (h + 28) - pan.y;
      const hit = taken.some((b) => x < b.x + b.w && x + w > b.x && y < b.y + b.h && y + h > b.y);
      if (!hit) return { x, y, w, h };
    }
    return { x: 40 - pan.x, y: 40 - pan.y, w, h };
  }

  function ensureBox(id: string) {
    if (!boxes[id]) boxes[id] = freeSpot(520, 340);
    bringToFront(id);
  }

  function bringToFront(id: string) {
    if (order[order.length - 1] === id) return;
    order = [...order.filter((o) => o !== id), id];
  }

  function z(id: string) {
    const i = order.indexOf(id);
    return i < 0 ? 1 : i + 2;
  }

  function animateLayout() {
    if (reduce) return;
    switching = true;
    setTimeout(() => (switching = false), 420);
  }

  function setMode(next: "tabs" | "canvas") {
    if (next === mode) return;
    if (next === "canvas") tabs.forEach((tb) => ensureBox(tb.id));
    animateLayout();
    mode = next;
  }

  function boxStyle(id: string): string {
    if (mode === "tabs") return "";
    const b = boxes[id];
    if (!b) return "";
    return `left:${b.x}px;top:${b.y}px;width:${b.w}px;height:${b.h}px;z-index:${z(id)}`;
  }

  /** Drag to move or resize (from the bottom-right corner) any box on the canvas. */
  function startDrag(e: PointerEvent, id: string, get: () => Box, set: (b: Box) => void, edge: "move" | "se" = "move") {
    if (e.button !== 0 || mode !== "canvas") return;
    e.preventDefault();
    e.stopPropagation();
    bringToFront(id);
    const start = { ...get() };
    const sx = e.clientX;
    const sy = e.clientY;
    dragging = true;
    const move = (ev: PointerEvent) => {
      const dx = ev.clientX - sx;
      const dy = ev.clientY - sy;
      if (edge === "move") set({ ...start, x: start.x + dx, y: start.y + dy });
      else set({ ...start, w: Math.max(260, start.w + dx), h: Math.max(160, start.h + dy) });
    };
    const up = () => {
      dragging = false;
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      saveCanvas();
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
  }

  function startPan(e: PointerEvent) {
    if (mode !== "canvas" || e.button !== 0) return;
    const el = e.target as HTMLElement;
    if (!el.classList.contains("stage") && !el.classList.contains("layer")) return;
    const s = { ...pan };
    const sx = e.clientX;
    const sy = e.clientY;
    dragging = true;
    const move = (ev: PointerEvent) => (pan = { x: s.x + ev.clientX - sx, y: s.y + ev.clientY - sy });
    const up = () => {
      dragging = false;
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      saveCanvas();
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
  }

  function addNote() {
    const b = freeSpot(260, 200);
    const id = `note-${Date.now().toString(36)}`;
    notes.push({ id, text: "", ...b });
    bringToFront(id);
    saveCanvas();
  }

  function addPreview() {
    const task = selectedTask ?? tasks[0];
    if (!task) return;
    const b = freeSpot(460, 340);
    const id = `prev-${Date.now().toString(36)}`;
    previews.push({ id, port: task.port, nonce: 0, ...b });
    bringToFront(id);
  }

  function arrange() {
    const ids = tabs.map((tb) => tb.id);
    const count = ids.length + notes.length + previews.length;
    // Fit the grid to the visible canvas: as many columns as fit at 420 px or wider.
    const room = canvasW() - 64;
    const cols = Math.max(1, Math.min(count, Math.floor((room + 24) / (420 + 24))));
    const w = Math.floor((room - (cols - 1) * 24) / cols);
    const h = Math.round(Math.min(380, Math.max(260, w * 0.62)));
    const at = (i: number) => ({ x: 32 + (i % cols) * (w + 24), y: 32 + Math.floor(i / cols) * (h + 24) });
    ids.forEach((id, i) => (boxes[id] = { ...at(i), w, h }));
    let i = ids.length;
    for (const n of notes) Object.assign(n, at(i++), { w, h });
    for (const p of previews) Object.assign(p, at(i++), { w, h });
    pan = { x: 0, y: 0 };
    animateLayout();
    saveCanvas();
  }

  // ---------- Tasks and tabs ----------
  function openTask(task: Task) {
    selectedTaskId = task.id;
    const existing = tabs.find((tb) => tb.kind === "agent" && tb.taskId === task.id && tb.alive);
    if (existing) {
      activeTabId = existing.id;
      if (mode === "canvas") bringToFront(existing.id);
      return;
    }
    const id = nextTermId();
    tabs.push({
      id,
      kind: "agent",
      taskId: task.id,
      projectId: task.project_id,
      title: task.title,
      alive: true,
      start: async (cols, rows, ch) => {
        await api.openTaskTerminal(task.id, id, cols, rows, ch);
        task.started = true;
      },
    });
    activeTabId = id;
    if (mode === "canvas") ensureBox(id);
  }

  function openShell() {
    const project = selectedProject;
    if (!project) {
      addingProject = true;
      return;
    }
    const taskId = selectedTask && selectedTask.project_id === project.id ? selectedTask.id : null;
    const id = nextTermId();
    const where = project.location.kind === "wsl" ? project.location.distro.toLowerCase() : "windows";
    tabs.push({
      id,
      kind: "shell",
      taskId,
      projectId: project.id,
      title: `${t("tabs.terminal")} · ${where}`,
      alive: true,
      start: (cols, rows, ch) => api.openShell(project.id, taskId, id, cols, rows, ch),
    });
    activeTabId = id;
    if (mode === "canvas") ensureBox(id);
  }

  function selectTab(tab: Tab) {
    activeTabId = tab.id;
    if (tab.taskId) selectedTaskId = tab.taskId;
    if (mode === "canvas") bringToFront(tab.id);
  }

  function closeTab(id: string) {
    const i = tabs.findIndex((tb) => tb.id === id);
    if (i < 0) return;
    tabs.splice(i, 1);
    delete boxes[id];
    if (activeTabId === id) {
      const next = tabs[Math.min(i, tabs.length - 1)];
      activeTabId = next?.id ?? null;
      if (next?.taskId) selectedTaskId = next.taskId;
    }
  }

  async function removeTask(task: Task) {
    const project = projects.find((p) => p.id === task.project_id);
    const plain = !!project && !project.git;
    const ok = await ask(
      plain ? t("ask.deleteTaskPlain", { title: task.title }) : t("ask.deleteTask", { title: task.title, branch: task.branch }),
      { title: t("side.deleteTask"), kind: "warning", okLabel: t("ask.delete"), cancelLabel: t("ask.cancel") },
    );
    if (!ok) return;
    for (const tb of tabs.filter((tb) => tb.taskId === task.id)) closeTab(tb.id);
    try {
      await api.deleteTask(task.id);
      tasks = tasks.filter((tk) => tk.id !== task.id);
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
      if (selectedTask?.project_id === project.id) selectedTaskId = null;
      tasks = tasks.filter((tk) => tk.project_id !== project.id);
      say(t("msg.projectRemoved", { name: project.name }));
    } catch (e) {
      say(errorText(e), true);
    }
  }

  async function refreshChanges() {
    const id = selectedTaskId;
    if (!id) {
      changes = [];
      return;
    }
    try {
      const list = await api.taskChanges(id);
      if (id === selectedTaskId) {
        changes = list;
        changesError = "";
      }
    } catch (e) {
      if (id === selectedTaskId) changesError = errorText(e);
    }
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

  async function showDiff() {
    if (!selectedTask) return;
    const task = selectedTask;
    try {
      diffView = { title: t("diff.title", { title: task.title }), diff: await api.taskDiff(task.id) };
    } catch (e) {
      say(errorText(e), true);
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
        label: task.title,
        hint: `${project?.name ?? ""} · ${agentLabel[task.agent]} · ${t(`status.${st}`)}`,
        dot: st,
        run: () => openTask(task),
      });
    }
    const act = (id: string, label: string, run: () => void, kbd?: string) =>
      items.push({ id: `act-${id}`, group: t("pal.actions"), label, kbd, run });
    act("new-task", t("side.newTask"), () => (selectedProject ? (newTaskFor = selectedProject) : (addingProject = true)), "Ctrl+Shift+N");
    act("terminal", t("pal.newTerminal"), openShell, "Ctrl+Shift+T");
    act("add-project", t("side.addProject"), () => (addingProject = true));
    act("mode", mode === "tabs" ? t("pal.toCanvas") : t("pal.toTabs"), () => setMode(mode === "tabs" ? "canvas" : "tabs"), "Ctrl+Shift+L");
    act("sidebar", sideOpen ? t("side.hide") : t("side.show"), toggleSide, "Ctrl+Shift+B");
    act("panel", panelOpen ? t("panel.hide") : t("panel.show"), togglePanel, "Ctrl+Shift+J");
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
        hint: project.location.kind === "wsl" ? `WSL · ${project.location.distro}` : "Windows",
        run: () => (newTaskFor = project),
      });
    }
    return items;
  });

  function onKey(e: KeyboardEvent) {
    if (e.ctrlKey && !e.shiftKey && !e.altKey && e.key.toLowerCase() === "k") {
      // Inside a terminal Ctrl+K belongs to the shell (kill-line); Ctrl+Shift+K works everywhere.
      if ((e.target as HTMLElement | null)?.closest?.(".xterm")) return;
      showPalette = !showPalette;
    } else if (e.ctrlKey && !e.shiftKey && e.key === ",") {
      showSettings = true;
    } else if (e.ctrlKey && e.shiftKey) {
      const k = e.key.toLowerCase();
      if (k === "n" && selectedProject) newTaskFor = selectedProject;
      else if (k === "t") openShell();
      else if (k === "w" && activeTabId) closeTab(activeTabId);
      else if (k === "l") setMode(mode === "tabs" ? "canvas" : "tabs");
      else if (k === "k") showPalette = !showPalette;
      else if (k === "b") toggleSide();
      else if (k === "j") togglePanel();
      else return;
    } else return;
    e.preventDefault();
    e.stopPropagation();
  }

  onMount(() => {
    loadCanvas();
    initUpdater();
    load()
      .then(() => {
        if (!isPreview || !tasks[0]) return;
        const view = new URLSearchParams(location.search).get("view");
        if (view === "welcome") return;
        openTask(tasks[0]);
        if (view === "canvas") {
          openTask(tasks[1]);
          openShell();
          notes = [{ id: "n1", text: "Plano\n- webhook de pagamento\n- testes\n- revisar antes do merge", x: 0, y: 0, w: 250, h: 190 }];
          previews = [{ id: "p1", port: 3101, nonce: 0, x: 0, y: 0, w: 420, h: 300 }];
          setMode("canvas");
          arrange();
        }
      })
      .catch((e) => say(errorText(e), true));
    const un: Array<() => void> = [];
    listen<{ task_id: string; status: Status }>("task-status", (ev) => {
      statuses[ev.payload.task_id] = ev.payload.status;
      if (ev.payload.task_id === selectedTaskId) refreshChanges();
    }).then((u) => un.push(u));
    listen<{ id: string; code: number | null }>("pty-exit", (ev) => {
      const tab = tabs.find((tb) => tb.id === ev.payload.id);
      if (tab) tab.alive = false;
    }).then((u) => un.push(u));

    const tickMem = () =>
      api
        .memoryMb()
        .then((m) => (memory = m))
        .catch(() => {});
    tickMem();
    const memTimer = setInterval(tickMem, 5000);
    const changesTimer = setInterval(refreshChanges, 4000);
    return () => {
      un.forEach((u) => u());
      clearInterval(memTimer);
      clearInterval(changesTimer);
    };
  });

  $effect(() => {
    void selectedTaskId;
    changes = [];
    changesError = "";
    refreshChanges();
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

{#snippet xIcon()}
  <svg width="9" height="9" viewBox="0 0 10 10" aria-hidden="true"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" stroke-width="1.4" /></svg>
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
    <div class="brand" data-tauri-drag-region>{@render logo(20)}Raya</div>
    <div class="modes" role="group" aria-label="View">
      <span class="pill" class:right={mode === "canvas"} aria-hidden="true"></span>
      <button class:on={mode === "tabs"} onclick={() => setMode("tabs")} use:tip={"Ctrl+Shift+L"}>{t("mode.tabs")}</button>
      <button class:on={mode === "canvas"} onclick={() => setMode("canvas")} use:tip={"Ctrl+Shift+L"}>{t("mode.canvas")}</button>
    </div>
    <button class="search-pill" onclick={() => (showPalette = true)} aria-label={t("pal.placeholder")}>
      <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="M21 21l-4-4" /></svg>
      <span>{t("pal.placeholder")}</span>
      <kbd>Ctrl K</kbd>
    </button>
    <div class="drag" data-tauri-drag-region>
      {#if selectedTask}
        <span class="crumb" data-tauri-drag-region>{selectedProject?.name} / <strong>{selectedTask.title}</strong></span>
      {/if}
    </div>
    {#if mode === "tabs"}
      <button class="icon-btn side-toggle panel-toggle" aria-label={panelOpen ? t("panel.hide") : t("panel.show")} aria-pressed={!panelOpen} use:tip={`${panelOpen ? t("panel.hide") : t("panel.show")} · Ctrl+Shift+J`} onclick={togglePanel} transition:fade={{ duration: d(120) }}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" aria-hidden="true">
          <rect x="3" y="4" width="18" height="16" rx="3" />
          <path d="M15 4v16" />
          <path class="side-fill" class:on={panelOpen} d="M16.5 6.5h3v11h-3z" fill="currentColor" stroke="none" />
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

  <div class="body">
    <nav class="sidebar" class:closed={!sideOpen} aria-label={t("side.projects")} inert={!sideOpen}>
      <div class="side-head">
        <span>{t("side.projects")}</span>
        <button class="icon-btn" aria-label={t("side.addProject")} use:tip={t("side.addProject")} onclick={() => (addingProject = true)}>{@render plus(14)}</button>
      </div>

      <div class="projects">
        {#if projects.length === 0}
          <p class="empty-side">{t("side.empty")}</p>
        {/if}
        {#each projects as project (project.id)}
          {@const projectTasks = tasks.filter((tk) => tk.project_id === project.id)}
          <div class="project">
            <div class="project-row">
              <button class="project-toggle" aria-expanded={!collapsed[project.id]} onclick={() => (collapsed[project.id] = !collapsed[project.id])}>
                <svg class:closed={collapsed[project.id]} width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M6 9l6 6 6-6" /></svg>
                <span class="pname">{project.name}</span>
              </button>
              {#if !project.git}<span class="loc plain">{t("side.noGit")}</span>{/if}
              <span class="loc" class:wsl={project.location.kind === "wsl"}>{project.location.kind === "wsl" ? "WSL" : "Windows"}</span>
              <button class="icon-btn small project-del" aria-label="{t('side.removeProject')}: {project.name}" use:tip={t("side.removeProject")} onclick={() => removeProject(project)}>
                <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13" /></svg>
              </button>
              <button class="icon-btn small" aria-label={t("side.newTaskIn", { name: project.name })} use:tip={t("side.newTask")} onclick={() => (newTaskFor = project)}>{@render plus(13)}</button>
            </div>
            {#if !collapsed[project.id]}
              <div class="tasks" transition:fly={{ y: -4, duration: d(160) }}>
                {#each projectTasks as task (task.id)}
                  {@const st = statusOf(task.id)}
                  <div class="task" class:selected={task.id === selectedTaskId} in:fly={{ x: -8, duration: d(200), easing: cubicOut }}>
                    <button class="task-main" onclick={() => openTask(task)}>
                      <span class="dot {st}"></span>
                      <span class="task-text">
                        <span class="task-title">
                          {task.title}
                          {#if st === "waiting"}<span class="badge">{t("status.waiting")}</span>{/if}
                        </span>
                        <span class="task-sub">{agentLabel[task.agent]} · {t(`status.${st}`)}</span>
                      </span>
                    </button>
                    <button class="icon-btn small task-del" aria-label="{t('side.deleteTask')}: {task.title}" use:tip={t("side.deleteTask")} onclick={() => removeTask(task)}>
                      <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13" /></svg>
                    </button>
                  </div>
                {:else}
                  <div class="no-tasks">
                    {t("side.noTasks")}
                    <button class="link" onclick={() => (newTaskFor = project)}>{t("side.firstTask")}</button>
                    ·
                    <button class="link" onclick={() => removeProject(project)}>{t("side.removeProject")}</button>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {/each}
      </div>

      <div class="side-foot">
        <button class="new-task" disabled={!selectedProject} onclick={() => selectedProject && (newTaskFor = selectedProject)}>
          {@render plus(14)}
          {t("side.newTask")}
          <span class="keys"><kbd>Ctrl</kbd><kbd>⇧</kbd><kbd>N</kbd></span>
        </button>
      </div>
    </nav>

    <main class="center">
      {#if mode === "tabs"}
        <div class="tabstrip" role="tablist">
          {#each tabs as tab (tab.id)}
            {@const st = tab.taskId ? statusOf(tab.taskId) : null}
            <div class="tab" class:active={tab.id === activeTabId} role="presentation" in:fly={{ y: 6, duration: d(180), easing: cubicOut }}>
              <button role="tab" aria-selected={tab.id === activeTabId} class="tab-btn" onclick={() => selectTab(tab)}>
                {#if tab.kind === "agent"}<span class="dot {st}"></span>{:else}<span class="mono prompt-ico">&gt;_</span>{/if}
                <span class="tab-title" class:dead={!tab.alive}>{tab.title}</span>
              </button>
              <button class="tab-x" aria-label={t("tabs.close")} onclick={() => closeTab(tab.id)}>{@render xIcon()}</button>
            </div>
          {/each}
          <button class="icon-btn" aria-label={t("tabs.newTerminal")} use:tip={`${t("tabs.newTerminal")} · Ctrl+Shift+T`} onclick={openShell}>{@render plus(14)}</button>
        </div>

        {#if selectedTask && tabs.find((tb) => tb.id === activeTabId)?.taskId === selectedTask.id}
          <div class="taskbar mono">
            {#if selectedTask.branch}<span class="hl">{selectedTask.branch}</span>{/if}
            <span title={selectedTask.worktree}>{selectedTask.worktree}</span>
            <span>{t("task.port")} <span class="hl">{selectedTask.port}</span></span>
            <span>{selectedProject ? locationLabel(selectedProject.location) : ""}</span>
          </div>
        {/if}
      {/if}

      <div
        class="stage"
        class:is-canvas={mode === "canvas"}
        class:switching
        class:dragging
        role="presentation"
        onpointerdown={startPan}
        style={mode === "canvas" ? `background-position:${pan.x}px ${pan.y}px` : ""}
      >
        <div class="layer" style={mode === "canvas" ? `transform:translate(${pan.x}px,${pan.y}px)` : ""}>
          {#each tabs as tab (tab.id)}
            {@const st = tab.taskId ? statusOf(tab.taskId) : null}
            <div
              class="pane"
              class:active={tab.id === activeTabId}
              class:on-top={mode === "canvas" && order[order.length - 1] === tab.id}
              style={boxStyle(tab.id)}
              role="presentation"
              onpointerdown={() => mode === "canvas" && selectTab(tab)}
            >
              <div class="card-head" role="presentation" onpointerdown={(e) => startDrag(e, tab.id, () => boxes[tab.id], (b) => (boxes[tab.id] = b))}>
                {#if tab.kind === "agent"}<span class="dot {st}"></span>{:else}<span class="mono prompt-ico">&gt;_</span>{/if}
                <span class="card-title">{tab.title}</span>
                {#if st && tab.kind === "agent"}<span class="card-sub">{t(`status.${st}`)}</span>{/if}
                <button class="tab-x" aria-label={t("tabs.close")} onpointerdown={(e) => e.stopPropagation()} onclick={() => closeTab(tab.id)}>{@render xIcon()}</button>
              </div>
              <div class="pane-body">
                <TerminalView termId={tab.id} visible={mode === "canvas" || tab.id === activeTabId} focus={tab.id === activeTabId} start={tab.start} />
              </div>
              <div class="resize" role="presentation" onpointerdown={(e) => startDrag(e, tab.id, () => boxes[tab.id], (b) => (boxes[tab.id] = b), "se")}></div>
            </div>
          {/each}

          {#if mode === "canvas"}
            {#each notes as note (note.id)}
              <div class="note" style="left:{note.x}px;top:{note.y}px;width:{note.w}px;height:{note.h}px;z-index:{z(note.id)}" in:fly={{ y: 10, duration: d(220), easing: cubicOut }}>
                <div class="note-head" role="presentation" onpointerdown={(e) => startDrag(e, note.id, () => note, (b) => Object.assign(note, b))}>
                  <span>{en ? "NOTE" : "NOTA"}</span>
                  <button class="tab-x" aria-label={t("tabs.close")} onpointerdown={(e) => e.stopPropagation()} onclick={() => ((notes = notes.filter((n) => n.id !== note.id)), saveCanvas())}>{@render xIcon()}</button>
                </div>
                <textarea bind:value={note.text} oninput={saveCanvas} onpointerdown={() => bringToFront(note.id)} placeholder="…"></textarea>
                <div class="resize" role="presentation" onpointerdown={(e) => startDrag(e, note.id, () => note, (b) => Object.assign(note, b), "se")}></div>
              </div>
            {/each}

            {#each previews as pv (pv.id)}
              <div class="pv" style="left:{pv.x}px;top:{pv.y}px;width:{pv.w}px;height:{pv.h}px;z-index:{z(pv.id)}" in:fly={{ y: 10, duration: d(220), easing: cubicOut }}>
                <div class="card-head" role="presentation" onpointerdown={(e) => startDrag(e, pv.id, () => pv, (b) => Object.assign(pv, b))}>
                  <span class="url mono">localhost:{pv.port}</span>
                  <button class="tab-x" aria-label="Reload" onpointerdown={(e) => e.stopPropagation()} onclick={() => (pv.nonce += 1)}>
                    <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" aria-hidden="true"><path d="M21 12a9 9 0 1 1-3-6.7L21 8M21 3v5h-5" /></svg>
                  </button>
                  <button class="tab-x" aria-label={t("tabs.close")} onpointerdown={(e) => e.stopPropagation()} onclick={() => (previews = previews.filter((p) => p.id !== pv.id))}>{@render xIcon()}</button>
                </div>
                {#key pv.nonce}
                  {#if isPreview}
                    <div class="pv-fake"><b>{en ? "Order #1042" : "Pedido #1042"}</b><span>{en ? "Payment confirmed" : "Pagamento confirmado"}</span><i></i></div>
                  {:else}
                    <iframe title="localhost:{pv.port}" src="http://localhost:{pv.port}/"></iframe>
                  {/if}
                {/key}
                <div class="resize" role="presentation" onpointerdown={(e) => startDrag(e, pv.id, () => pv, (b) => Object.assign(pv, b), "se")}></div>
              </div>
            {/each}
          {/if}
        </div>

        {#if tabs.length === 0}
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
                <button class="btn" class:primary={projects.length > 0} disabled={projects.length === 0} onclick={() => (newTaskFor = selectedProject)}>{t("side.newTask")}</button>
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
              <span class="sc"><span class="keys"><kbd>Ctrl</kbd><kbd>⇧</kbd><kbd>L</kbd></span>{t("mode.tabs")} / {t("mode.canvas")}</span>
              <span class="sc"><span class="keys"><kbd>Ctrl</kbd><kbd>,</kbd></span>{t("side.settings")}</span>
            </div>
          </div>
        {/if}

        {#if mode === "canvas"}
          <div class="toolbar" role="toolbar" transition:fly={{ y: 16, duration: d(220), easing: cubicOut }}>
            <button onclick={openShell}>{@render plus(13)} Terminal</button>
            <button onclick={addNote}>{@render plus(13)} {en ? "Note" : "Nota"}</button>
            <button onclick={addPreview} disabled={!tasks.length}>{@render plus(13)} {en ? "Preview" : "Prévia"}</button>
            <span class="sep"></span>
            <button onclick={arrange}>{en ? "Arrange" : "Organizar"}</button>
          </div>
        {/if}
      </div>
    </main>

    {#if mode === "tabs" && panelOpen}
      <aside class="panel" aria-label={t("panel.changes")} transition:fly={{ x: 24, duration: d(220), easing: cubicOut }}>
        {#if selectedTask && selectedProject && !selectedProject.git}
          <section>
            <h2>{t("panel.changes")}</h2>
            <p class="muted small">{t("panel.noGit")}</p>
          </section>
        {:else if selectedTask}
          <section>
            <h2>{t("panel.changes")} · {changes.length === 1 ? t("panel.file") : t("panel.files", { n: changes.length })}</h2>
            {#if changesError}
              <p class="muted small err-text">{changesError}</p>
            {:else if changes.length === 0}
              <p class="muted small">{t("panel.nothing")}</p>
            {:else}
              <div class="files mono">
                {#each changes.slice(0, 40) as c (c.path)}
                  <div class="file">
                    <span class="fpath" title={c.path}>{c.path}</span>
                    {#if c.kind === "new"}<span class="add">{t("panel.new")}</span>
                    {:else if c.kind === "binary"}<span class="muted">{t("panel.binary")}</span>
                    {:else}<span><span class="add">+{c.added}</span> <span class="del">−{c.removed}</span></span>{/if}
                  </div>
                {/each}
                {#if changes.length > 40}<div class="muted">{t("panel.more", { n: changes.length - 40 })}</div>{/if}
              </div>
              <div class="total mono"><span class="add">+{totals.added}</span> <span class="del">−{totals.removed}</span></div>
            {/if}
            <div class="actions">
              <button class="btn ico" onclick={showDiff}>
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M12 3v18M5 8h4M7 6v4M15 16h4" /></svg>
                {t("panel.diff")}
              </button>
              <button class="btn ico" disabled={busyAction !== ""} onclick={() => action("code", () => api.openVscode(selectedTask!.id), t("panel.vscodeOk"))}>
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M14 4h6v6M20 4l-9 9M18 14v5a1 1 0 0 1-1 1H5a1 1 0 0 1-1-1V7a1 1 0 0 1 1-1h5" /></svg>
                {t("panel.vscode")}
              </button>
              <button class="btn ico primary" disabled={busyAction !== ""} onclick={() => action("merge", () => api.taskMerge(selectedTask!.id), t("panel.merged", { b: selectedProject?.base_branch ?? "main" }))}>
                {#if busyAction === "merge"}<span class="spin" aria-hidden="true"></span>{:else}
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="12" r="2" /><path d="M6 7v10M6 9c0 3 3 3 10 3" /></svg>
                {/if}
                {busyAction === "merge" ? t("panel.merging") : t("panel.merge", { b: selectedProject?.base_branch ?? "main" })}
              </button>
              <button class="btn ico" disabled={busyAction !== ""} onclick={() => action("pr", () => api.taskPr(selectedTask!.id))}>
                {#if busyAction === "pr"}<span class="spin" aria-hidden="true"></span>{:else}
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="19" r="2" /><path d="M6 7v10M18 17V9a3 3 0 0 0-3-3h-4M13 4l-2 2 2 2" /></svg>
                {/if}
                {busyAction === "pr" ? t("panel.prBusy") : t("panel.pr")}
              </button>
            </div>
          </section>
        {:else}
          <section>
            <h2>{t("panel.changes")}</h2>
            <p class="muted small">{t("panel.pick")}</p>
          </section>
        {/if}

        {#if selectedTask}
          <section>
            <h2>{t("panel.env")}</h2>
            <dl>
              <dt>{t("panel.agent")}</dt><dd>{agentLabel[selectedTask.agent]}</dd>
              <dt>{t("panel.state")}</dt><dd><span class="dot {statusOf(selectedTask.id)}"></span> {t(`status.${statusOf(selectedTask.id)}`)}</dd>
              <dt>{t("panel.port")}</dt><dd class="mono">{selectedTask.port}</dd>
              {#if selectedTask.branch}<dt>{t("panel.branch")}</dt><dd class="mono"><span class="clip" use:tip={selectedTask.branch}>{selectedTask.branch}</span></dd>{/if}
              <dt>{t("panel.disk")}</dt><dd>{selectedProject?.location.kind === "wsl" ? t("panel.diskLinux") : t("panel.diskWindows")}</dd>
            </dl>
            <p class="muted small">{t("panel.portHint")}</p>
          </section>
        {/if}

        {#each tasks.filter((tk) => tk.id !== selectedTaskId && statusOf(tk.id) === "waiting").slice(0, 1) as w (w.id)}
          <section class="waiting-card" in:fly={{ y: 12, duration: d(220), easing: cubicOut }}>
            <div class="w-title"><span class="dot waiting"></span>{t("panel.waitingOther", { title: w.title })}</div>
            <button class="btn amber ico" onclick={() => openTask(w)}>
              {t("panel.openTask")}
              <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5 12h14M13 6l6 6-6 6" /></svg>
            </button>
          </section>
        {/each}
      </aside>
    {/if}
  </div>

  <footer class="statusbar">
    {#if wslDistro}<span><span class="ok">●</span> WSL {wslDistro}</span>{:else}<span>{t("bar.noWsl")}</span>{/if}
    <span>{runningAgents === 1 ? t("bar.agent") : t("bar.agents", { n: runningAgents })}</span>
    {#if waitingCount > 0}<span class="warn">{t("bar.waiting", { n: waitingCount })}</span>{/if}
    <span class="mem" use:tip={t("bar.memHint")}>{memory === null ? "" : t("bar.mem", { n: memory })}</span>
  </footer>

  {#if updater.available && !updater.dismissed}
    <div class="update" role="status" transition:fly={{ y: 16, duration: d(260), easing: cubicOut }}>
      <div class="upd-icon">{@render logo(22)}</div>
      <div class="upd-text">
        <strong>{t("upd.available", { v: updater.available.version })}</strong>
        {#if updater.phase === "downloading"}
          <span>{t("upd.downloading", { p: Math.round(updater.progress * 100) })}</span>
          <div class="upd-bar"><i style="width:{updater.progress * 100}%"></i></div>
        {:else if updater.phase === "installing"}
          <span>{t("upd.installing")}</span>
        {:else if updater.phase === "error"}
          <span class="upd-err">{t("upd.failed")}</span>
        {:else if updater.available.notes}
          <span class="upd-notes">{updater.available.notes}</span>
        {/if}
      </div>
      {#if updater.phase !== "downloading" && updater.phase !== "installing"}
        <div class="upd-actions">
          <button class="btn ghost" onclick={() => (updater.dismissed = true)}>{t("upd.later")}</button>
          <button class="btn primary" onclick={installUpdate}>{t("upd.update")}</button>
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
    onClose={() => (newTaskFor = null)}
    onCreated={(task) => {
      tasks.push(task);
      newTaskFor = null;
      openTask(tasks[tasks.length - 1]);
    }}
  />
{/if}
{#if addingProject}
  <AddProjectDialog
    {distros}
    onClose={() => (addingProject = false)}
    onAdded={(p) => {
      projects.push(p);
      addingProject = false;
      newTaskFor = p;
    }}
  />
{/if}
{#if diffView}
  <DiffModal title={diffView.title} diff={diffView.diff} onClose={() => (diffView = null)} />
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
  .brand {
    display: flex;
    align-items: center;
    gap: 9px;
    font-weight: 650;
    font-size: 14px;
    letter-spacing: -0.01em;
  }
  .modes {
    position: relative;
    display: grid;
    grid-template-columns: 1fr 1fr;
    padding: 3px;
    border: 1px solid #2a2f37;
    border-radius: 9px;
    background: #16191e;
  }
  .modes .pill {
    position: absolute;
    top: 3px;
    bottom: 3px;
    left: 3px;
    width: calc(50% - 3px);
    border-radius: 6px;
    background: #2a2f37;
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.4);
    transition: transform 280ms var(--spring);
  }
  .modes .pill.right {
    transform: translateX(100%);
  }
  .modes button {
    position: relative;
    height: 26px;
    padding: 0 14px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--muted);
    font-size: 12px;
    font-weight: 500;
    transition: color 200ms var(--ease);
  }
  .modes button.on {
    color: var(--text);
  }
  .drag {
    flex: 1;
    height: 100%;
    display: flex;
    align-items: center;
    min-width: 0;
  }
  .crumb {
    color: var(--muted);
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .crumb strong {
    color: var(--text);
    font-weight: 500;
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
    width: 272px;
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
    min-width: 272px;
  }
  .sidebar.closed {
    width: 0;
    border-right-color: transparent;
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
  .projects {
    flex: 1;
    overflow-y: auto;
    padding: 0 8px;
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
  .project-toggle {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    text-align: left;
    transition: background-color 120ms var(--ease);
  }
  .project-toggle:hover {
    background: var(--raised);
  }
  .project-toggle svg {
    color: var(--muted);
    transition: transform 200ms var(--ease);
    flex-shrink: 0;
  }
  .project-toggle svg.closed {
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
  .badge {
    display: inline-block;
    margin-left: 4px;
    padding: 1px 6px;
    border-radius: 10px;
    background: var(--amber);
    color: var(--amber-ink);
    font-size: 10px;
    font-weight: 600;
    vertical-align: 1px;
  }
  .task-sub {
    font-size: 12px;
    color: var(--muted);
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

  /* ---------- Stage: tabs and canvas share the same terminal panes ---------- */
  .stage {
    position: relative;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }
  .stage.is-canvas {
    background-color: #0a0c0f;
    background-image: radial-gradient(#242931 1px, transparent 1px);
    background-size: 22px 22px;
    cursor: grab;
  }
  .stage.is-canvas.dragging {
    cursor: grabbing;
  }
  .layer {
    position: absolute;
    inset: 0;
  }
  .stage.is-canvas .layer {
    will-change: transform;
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
  .stage.is-canvas .pane {
    visibility: visible;
    opacity: 1;
    border: 1px solid var(--line-2);
    border-radius: 12px;
    overflow: hidden;
    cursor: default;
    box-shadow: 0 18px 40px -16px rgba(0, 0, 0, 0.8);
  }
  .stage.is-canvas .pane.on-top {
    border-color: #3a5a48;
    box-shadow:
      0 0 0 3px #13201a,
      0 18px 40px -16px rgba(0, 0, 0, 0.8);
  }
  .stage.switching .pane,
  .stage.switching .note,
  .stage.switching .pv {
    transition:
      left 380ms var(--ease),
      top 380ms var(--ease),
      width 380ms var(--ease),
      height 380ms var(--ease),
      opacity 240ms var(--ease),
      border-radius 380ms var(--ease);
  }
  .card-head {
    display: none;
  }
  .stage.is-canvas .card-head {
    height: 36px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 0 4px 0 12px;
    border-bottom: 1px solid var(--line);
    background: var(--panel-2);
    cursor: grab;
    font-size: 12px;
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
  .resize {
    display: none;
  }
  .stage.is-canvas .resize {
    display: block;
    position: absolute;
    right: 0;
    bottom: 0;
    width: 16px;
    height: 16px;
    z-index: 3;
    cursor: nwse-resize;
    background: linear-gradient(135deg, transparent 55%, #4a5260 55%, #4a5260 62%, transparent 62%, transparent 75%, #4a5260 75%, #4a5260 82%, transparent 82%);
  }
  .note {
    position: absolute;
    display: flex;
    flex-direction: column;
    border: 1px solid #4a3f2a;
    border-radius: 12px;
    background: #2b2617;
    box-shadow: 0 18px 40px -16px rgba(0, 0, 0, 0.8);
    overflow: hidden;
  }
  .note-head {
    height: 30px;
    flex-shrink: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 2px 0 12px;
    cursor: grab;
    color: var(--amber);
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.08em;
  }
  .note textarea {
    flex: 1;
    margin: 0;
    padding: 4px 14px 14px;
    border: 0;
    background: transparent;
    color: #f3e7c8;
    font-size: 13px;
    line-height: 1.55;
    resize: none;
    outline: none;
    user-select: text;
  }
  .pv {
    position: absolute;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line-2);
    border-radius: 12px;
    background: #f4f5f7;
    box-shadow: 0 18px 40px -16px rgba(0, 0, 0, 0.8);
    overflow: hidden;
  }
  .pv .url {
    flex: 1;
    color: var(--mint);
    font-size: 11.5px;
  }
  .pv iframe {
    flex: 1;
    width: 100%;
    border: 0;
    background: #fff;
  }
  .pv-fake {
    flex: 1;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 22px;
    color: #1f2329;
  }
  .pv-fake span {
    color: #1f7a55;
    font-weight: 600;
  }
  .pv-fake i {
    width: 40%;
    height: 32px;
    margin-top: 10px;
    border-radius: 8px;
    background: #2b4a3b;
  }
  .toolbar {
    position: absolute;
    left: 50%;
    bottom: 18px;
    z-index: 999;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 2px;
    padding: 5px;
    border: 1px solid var(--line-2);
    border-radius: 12px;
    background: rgba(20, 23, 28, 0.92);
    backdrop-filter: blur(10px);
    box-shadow: 0 12px 30px rgba(0, 0, 0, 0.55);
  }
  .toolbar button {
    height: 34px;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding: 0 12px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text-2);
    font-size: 12px;
    transition: background-color 120ms var(--ease);
  }
  .toolbar button:hover:not(:disabled) {
    background: var(--raised);
    color: var(--text);
  }
  .toolbar .sep {
    width: 1px;
    height: 20px;
    margin: 0 4px;
    background: var(--line-2);
  }

  /* ---------- Welcome ---------- */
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
    width: 320px;
    flex-shrink: 0;
    display: flex;
    flex-direction: column;
    gap: 22px;
    padding: 16px;
    border-left: 1px solid var(--line);
    background: var(--panel);
    overflow-y: auto;
  }
  .panel h2 {
    margin: 0 0 10px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    color: var(--muted);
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
    gap: 6px;
    font-size: 12px;
    max-height: 260px;
    overflow-y: auto;
    user-select: text;
  }
  .file {
    display: flex;
    justify-content: space-between;
    gap: 10px;
  }
  .fpath {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    direction: rtl;
    text-align: left;
  }
  .total {
    margin-top: 8px;
    font-size: 12px;
    text-align: right;
  }
  .add {
    color: var(--mint);
  }
  .del {
    color: var(--red);
  }
  .actions {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
    margin-top: 14px;
  }
  dl {
    display: grid;
    grid-template-columns: auto 1fr;
    gap: 9px 12px;
    margin: 0 0 10px;
    font-size: 12px;
  }
  dt {
    color: var(--muted);
  }
  dd {
    margin: 0;
    text-align: right;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 6px;
  }
  .btn.ico {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    height: 36px;
    white-space: nowrap;
  }
  .btn.ico svg {
    flex-shrink: 0;
    opacity: 0.85;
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
  .waiting-card {
    margin-top: auto;
    padding: 14px;
    border: 1px solid #3a3222;
    border-radius: 12px;
    background: #1e1a12;
  }
  .w-title {
    display: flex;
    align-items: center;
    gap: 8px;
    font-weight: 600;
    margin-bottom: 12px;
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
  .update {
    position: fixed;
    right: 18px;
    bottom: 42px;
    z-index: 70;
    width: 380px;
    display: flex;
    align-items: flex-start;
    gap: 12px;
    padding: 14px;
    border: 1px solid var(--line-2);
    border-radius: 14px;
    background: rgba(22, 25, 30, 0.96);
    backdrop-filter: blur(12px);
    box-shadow: 0 18px 44px rgba(0, 0, 0, 0.55);
  }
  .upd-icon {
    width: 38px;
    height: 38px;
    flex-shrink: 0;
    display: grid;
    place-items: center;
    border-radius: 10px;
    background: var(--panel);
    border: 1px solid var(--line-2);
  }
  .upd-text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 3px;
    font-size: 12px;
    color: var(--muted);
  }
  .upd-text strong {
    color: var(--text);
    font-size: 13px;
    font-weight: 600;
  }
  .upd-notes {
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    -webkit-box-orient: vertical;
  }
  .upd-err {
    color: var(--red);
  }
  .upd-bar {
    height: 4px;
    margin-top: 6px;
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
    flex-direction: column;
    gap: 6px;
  }
  .upd-actions .btn {
    height: 30px;
    padding: 0 12px;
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
    z-index: 60;
    user-select: text;
  }
  .toast.bad {
    border-color: #5a2a26;
    color: #f6c1bc;
  }
</style>
