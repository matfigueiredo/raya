<script lang="ts">
  import { onMount } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { getCurrentWindow } from "@tauri-apps/api/window";
  import { ask } from "@tauri-apps/plugin-dialog";
  import type { Channel } from "@tauri-apps/api/core";
  import TerminalView from "./lib/Terminal.svelte";
  import NewTaskDialog from "./lib/NewTaskDialog.svelte";
  import AddProjectDialog from "./lib/AddProjectDialog.svelte";
  import DiffModal from "./lib/DiffModal.svelte";
  import {
    api,
    agentLabel,
    errorText,
    locationLabel,
    statusLabel,
    type FileChange,
    type Project,
    type Status,
    type Task,
  } from "./lib/api";
  import { isPreview } from "./lib/preview";

  interface Tab {
    id: string;
    kind: "agent" | "shell";
    taskId: string | null;
    projectId: string;
    title: string;
    alive: boolean;
    start: (cols: number, rows: number, ch: Channel<unknown>) => Promise<void>;
  }

  const win = getCurrentWindow();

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
  let diffView = $state<{ title: string; diff: string } | null>(null);

  let changes = $state<FileChange[]>([]);
  let changesError = $state("");
  let busyAction = $state("");
  let memory = $state<number | null>(null);
  let toast = $state<{ text: string; bad: boolean } | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | undefined;
  let termCounter = 0;

  let selectedTask = $derived(tasks.find((t) => t.id === selectedTaskId) ?? null);
  let selectedProject = $derived(
    selectedTask ? projects.find((p) => p.id === selectedTask.project_id) ?? null : projects[0] ?? null,
  );
  let runningAgents = $derived(tabs.filter((t) => t.kind === "agent" && t.alive).length);
  let waitingCount = $derived(Object.values(statuses).filter((s) => s === "waiting").length);
  let wslDistro = $derived(distros[0] ?? null);
  let totals = $derived(
    changes.reduce((acc, c) => ({ added: acc.added + (c.added ?? 0), removed: acc.removed + (c.removed ?? 0) }), {
      added: 0,
      removed: 0,
    }),
  );

  function say(text: string, bad = false) {
    toast = { text, bad };
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = null), bad ? 9000 : 4500);
  }

  async function load() {
    const s = await api.getState();
    projects = s.projects;
    tasks = s.tasks;
    statuses = s.statuses;
    distros = s.distros;
  }

  function statusOf(taskId: string): Status {
    return statuses[taskId] ?? "idle";
  }

  function nextTermId() {
    termCounter += 1;
    return `term-${Date.now().toString(36)}-${termCounter}`;
  }

  function openTask(task: Task) {
    selectedTaskId = task.id;
    const existing = tabs.find((t) => t.kind === "agent" && t.taskId === task.id && t.alive);
    if (existing) {
      activeTabId = existing.id;
      return;
    }
    const id = nextTermId();
    tabs.push({
      id,
      kind: "agent",
      taskId: task.id,
      projectId: task.project_id,
      title: `${task.title} · ${agentLabel[task.agent]}`,
      alive: true,
      start: async (cols, rows, ch) => {
        await api.openTaskTerminal(task.id, id, cols, rows, ch);
        task.started = true;
      },
    });
    activeTabId = id;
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
      title: `terminal · ${where}`,
      alive: true,
      start: (cols, rows, ch) => api.openShell(project.id, taskId, id, cols, rows, ch),
    });
    activeTabId = id;
  }

  function selectTab(tab: Tab) {
    activeTabId = tab.id;
    if (tab.taskId) selectedTaskId = tab.taskId;
  }

  function closeTab(id: string) {
    const i = tabs.findIndex((t) => t.id === id);
    if (i < 0) return;
    tabs.splice(i, 1);
    if (activeTabId === id) {
      const next = tabs[Math.min(i, tabs.length - 1)];
      activeTabId = next?.id ?? null;
      if (next?.taskId) selectedTaskId = next.taskId;
    }
  }

  async function removeTask(task: Task) {
    const ok = await ask(
      `Apagar a tarefa "${task.title}"?\n\nA pasta do worktree será apagada, inclusive mudanças sem commit. A branch ${task.branch} continua no repositório.`,
      { title: "Apagar tarefa", kind: "warning", okLabel: "Apagar", cancelLabel: "Cancelar" },
    );
    if (!ok) return;
    for (const t of tabs.filter((t) => t.taskId === task.id)) closeTab(t.id);
    try {
      await api.deleteTask(task.id);
      tasks = tasks.filter((t) => t.id !== task.id);
      if (selectedTaskId === task.id) selectedTaskId = null;
      say("Tarefa apagada. A branch continua no repositório.");
    } catch (e) {
      say(errorText(e), true);
    }
  }

  async function removeProject(project: Project) {
    try {
      await api.removeProject(project.id);
      projects = projects.filter((p) => p.id !== project.id);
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
      say(okText ?? (typeof out === "string" && out.trim() ? out.trim().split("\n").slice(-1)[0] : "Feito."));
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
      diffView = { title: `Mudanças · ${task.title}`, diff: await api.taskDiff(task.id) };
    } catch (e) {
      say(errorText(e), true);
    }
  }

  function onKey(e: KeyboardEvent) {
    if (!(e.ctrlKey && e.shiftKey)) return;
    const k = e.key.toLowerCase();
    if (k === "n" && selectedProject) newTaskFor = selectedProject;
    else if (k === "t") openShell();
    else if (k === "w" && activeTabId) closeTab(activeTabId);
    else return;
    e.preventDefault();
    e.stopPropagation();
  }

  onMount(() => {
    load()
      .then(() => {
        if (isPreview && tasks[0]) openTask(tasks[0]);
      })
      .catch((e) => say(errorText(e), true));
    const un: Array<() => void> = [];
    listen<{ task_id: string; status: Status }>("task-status", (ev) => {
      statuses[ev.payload.task_id] = ev.payload.status;
      if (ev.payload.task_id === selectedTaskId) refreshChanges();
    }).then((u) => un.push(u));
    listen<{ id: string; code: number | null }>("pty-exit", (ev) => {
      const tab = tabs.find((t) => t.id === ev.payload.id);
      if (tab) tab.alive = false;
    }).then((u) => un.push(u));

    const tickMem = () => api.memoryMb().then((m) => (memory = m)).catch(() => {});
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

<div class="shell">
  <header class="titlebar" data-tauri-drag-region>
    <div class="brand" data-tauri-drag-region>
      <svg width="20" height="20" viewBox="0 0 64 64" aria-hidden="true">
        <path d="M32 12C42 17 53 24 59 33C50 35 41 39 32 47C23 39 14 35 5 33C11 24 22 17 32 12Z" fill="#7DD3A8" />
        <path d="M32 45C33 51 36 55 43 58" fill="none" stroke="#7DD3A8" stroke-width="3.5" stroke-linecap="round" />
        <rect x="26" y="25" width="4" height="9" rx="2" fill="#121418" />
        <rect x="34" y="25" width="4" height="9" rx="2" fill="#121418" />
      </svg>
      Raya
    </div>
    <div class="modes" role="group" aria-label="Modo de visualização">
      <button class="on">Abas</button>
      <button disabled title="Em breve">Tela livre</button>
    </div>
    <div class="drag" data-tauri-drag-region>
      {#if selectedTask}
        <span class="crumb" data-tauri-drag-region>{selectedProject?.name} / <strong>{selectedTask.title}</strong></span>
      {/if}
    </div>
    <div class="winctl">
      <button aria-label="Minimizar" onclick={() => win.minimize()}>
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M0 5h10" stroke="currentColor" /></svg>
      </button>
      <button aria-label="Maximizar" onclick={() => win.toggleMaximize()}>
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><rect x="0.5" y="0.5" width="9" height="9" fill="none" stroke="currentColor" /></svg>
      </button>
      <button class="close" aria-label="Fechar" onclick={() => win.close()}>
        <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" /></svg>
      </button>
    </div>
  </header>

  <div class="body">
    <nav class="sidebar" aria-label="Projetos">
      <div class="side-head">
        <span>PROJETOS</span>
        <button class="icon-btn" aria-label="Adicionar projeto" title="Adicionar projeto" onclick={() => (addingProject = true)}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
        </button>
      </div>

      <div class="projects">
        {#if projects.length === 0}
          <div class="empty-side">
            <p>Adicione um repositório git para começar. Pode ser uma pasta do Windows ou do WSL.</p>
            <button class="btn primary" onclick={() => (addingProject = true)}>Adicionar projeto</button>
          </div>
        {/if}
        {#each projects as project (project.id)}
          {@const projectTasks = tasks.filter((t) => t.project_id === project.id)}
          <div class="project">
            <div class="project-row">
              <button
                class="project-toggle"
                aria-expanded={!collapsed[project.id]}
                onclick={() => (collapsed[project.id] = !collapsed[project.id])}
              >
                <svg class:closed={collapsed[project.id]} width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M6 9l6 6 6-6" /></svg>
                <span class="pname">{project.name}</span>
              </button>
              <span class="loc" class:wsl={project.location.kind === "wsl"}>
                {project.location.kind === "wsl" ? "WSL" : "Windows"}
              </span>
              <button class="icon-btn small" aria-label="Nova tarefa em {project.name}" title="Nova tarefa" onclick={() => (newTaskFor = project)}>
                <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
              </button>
            </div>
            {#if !collapsed[project.id]}
              <div class="tasks">
                {#each projectTasks as task (task.id)}
                  {@const st = statusOf(task.id)}
                  <div class="task" class:selected={task.id === selectedTaskId}>
                    <button class="task-main" onclick={() => openTask(task)}>
                      <span class="dot {st}"></span>
                      <span class="task-text">
                        <span class="task-title">
                          {task.title}
                          {#if st === "waiting"}<span class="badge">esperando você</span>{/if}
                        </span>
                        <span class="task-sub">{agentLabel[task.agent]} · {statusLabel[st]}</span>
                      </span>
                    </button>
                    <button class="icon-btn small task-del" aria-label="Apagar tarefa {task.title}" title="Apagar tarefa" onclick={() => removeTask(task)}>
                      <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13" /></svg>
                    </button>
                  </div>
                {:else}
                  <div class="no-tasks">
                    Nenhuma tarefa ainda.
                    <button class="link" onclick={() => (newTaskFor = project)}>Criar a primeira</button>
                    ·
                    <button class="link" onclick={() => removeProject(project)}>Remover projeto</button>
                  </div>
                {/each}
              </div>
            {/if}
          </div>
        {/each}
      </div>

      <div class="side-foot">
        <button class="new-task" disabled={!selectedProject} onclick={() => selectedProject && (newTaskFor = selectedProject)}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
          Nova tarefa <span class="mono kbd">Ctrl Shift N</span>
        </button>
      </div>
    </nav>

    <main class="center">
      <div class="tabstrip" role="tablist">
        {#each tabs as tab (tab.id)}
          {@const st = tab.taskId ? statusOf(tab.taskId) : null}
          <div class="tab" class:active={tab.id === activeTabId} role="presentation">
            <button role="tab" aria-selected={tab.id === activeTabId} class="tab-btn" onclick={() => selectTab(tab)}>
              {#if tab.kind === "agent"}<span class="dot {st}"></span>{:else}<span class="mono prompt-ico">&gt;_</span>{/if}
              <span class="tab-title" class:dead={!tab.alive}>{tab.title}</span>
            </button>
            <button class="tab-x" aria-label="Fechar aba" onclick={() => closeTab(tab.id)}>
              <svg width="9" height="9" viewBox="0 0 10 10" aria-hidden="true"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" stroke-width="1.4" /></svg>
            </button>
          </div>
        {/each}
        <button class="icon-btn" aria-label="Novo terminal" title="Novo terminal (Ctrl Shift T)" onclick={openShell}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
        </button>
      </div>

      {#if selectedTask && tabs.find((t) => t.id === activeTabId)?.taskId === selectedTask.id}
        <div class="taskbar mono">
          <span class="hl">{selectedTask.branch}</span>
          <span title={selectedTask.worktree}>{selectedTask.worktree}</span>
          <span>porta <span class="hl">{selectedTask.port}</span></span>
          <span>{selectedProject ? locationLabel(selectedProject.location) : ""}</span>
        </div>
      {/if}

      <div class="terms">
        {#each tabs as tab (tab.id)}
          <TerminalView termId={tab.id} active={tab.id === activeTabId} start={tab.start} />
        {/each}
        {#if tabs.length === 0}
          <div class="welcome">
            <h1>Vários agentes, cada um na sua raia.</h1>
            <p>
              Crie uma tarefa: a Raya abre um worktree e uma branch só dela, copia o <span class="mono">.env</span>, separa uma
              porta e inicia o Claude Code lá dentro.
            </p>
            <div class="welcome-actions">
              {#if projects.length === 0}
                <button class="btn primary" onclick={() => (addingProject = true)}>Adicionar projeto</button>
              {:else}
                <button class="btn primary" onclick={() => (newTaskFor = selectedProject)}>Nova tarefa</button>
                <button class="btn" onclick={openShell}>Abrir terminal</button>
              {/if}
            </div>
            <p class="keys mono">Ctrl Shift N nova tarefa · Ctrl Shift T terminal · Ctrl Shift W fecha a aba</p>
          </div>
        {/if}
      </div>
    </main>

    <aside class="panel" aria-label="Mudanças da tarefa">
      {#if selectedTask}
        <section>
          <h2>MUDANÇAS · {changes.length} {changes.length === 1 ? "ARQUIVO" : "ARQUIVOS"}</h2>
          {#if changesError}
            <p class="muted small">{changesError}</p>
          {:else if changes.length === 0}
            <p class="muted small">Nada mudou ainda nesta tarefa.</p>
          {:else}
            <div class="files mono">
              {#each changes.slice(0, 40) as c (c.path)}
                <div class="file">
                  <span class="fpath" title={c.path}>{c.path}</span>
                  {#if c.kind === "new"}<span class="add">novo</span>
                  {:else if c.kind === "binary"}<span class="muted">binário</span>
                  {:else}<span><span class="add">+{c.added}</span> <span class="del">−{c.removed}</span></span>{/if}
                </div>
              {/each}
              {#if changes.length > 40}<div class="muted">e mais {changes.length - 40}…</div>{/if}
            </div>
            <div class="total mono"><span class="add">+{totals.added}</span> <span class="del">−{totals.removed}</span></div>
          {/if}
          <div class="actions">
            <button class="btn" onclick={showDiff}>Ver diff</button>
            <button class="btn" disabled={busyAction !== ""} onclick={() => action("code", () => api.openVscode(selectedTask!.id), "Abrindo no VS Code…")}>Abrir no VS Code</button>
            <button class="btn primary" disabled={busyAction !== ""} onclick={() => action("merge", () => api.taskMerge(selectedTask!.id), `Branch juntada na ${selectedProject?.base_branch}.`)}>
              {busyAction === "merge" ? "Juntando…" : `Juntar na ${selectedProject?.base_branch ?? "main"}`}
            </button>
            <button class="btn" disabled={busyAction !== ""} onclick={() => action("pr", () => api.taskPr(selectedTask!.id))}>
              {busyAction === "pr" ? "Abrindo…" : "Abrir PR"}
            </button>
          </div>
        </section>

        <section>
          <h2>AMBIENTE DA TAREFA</h2>
          <dl>
            <dt>Agente</dt><dd>{agentLabel[selectedTask.agent]}</dd>
            <dt>Estado</dt><dd><span class="dot {statusOf(selectedTask.id)}"></span> {statusLabel[statusOf(selectedTask.id)]}</dd>
            <dt>Porta</dt><dd class="mono">{selectedTask.port}</dd>
            <dt>Branch</dt><dd class="mono" title={selectedTask.branch}>{selectedTask.branch}</dd>
            <dt>Disco</dt><dd>{selectedProject?.location.kind === "wsl" ? "Linux (rápido)" : "Windows"}</dd>
          </dl>
          <p class="muted small">A porta chega ao terminal como <span class="mono">$PORT</span>.</p>
        </section>

        {#each tasks.filter((t) => t.id !== selectedTaskId && statusOf(t.id) === "waiting").slice(0, 1) as w (w.id)}
          <section class="waiting-card">
            <div class="w-title"><span class="dot waiting"></span>{w.title} está esperando você</div>
            <div class="w-actions">
              <button class="btn amber" onclick={() => openTask(w)}>Abrir tarefa</button>
            </div>
          </section>
        {/each}
      {:else}
        <section>
          <h2>MUDANÇAS</h2>
          <p class="muted small">Escolha uma tarefa na barra lateral para ver o que o agente mudou.</p>
        </section>
      {/if}
    </aside>
  </div>

  <footer class="statusbar">
    {#if wslDistro}<span><span class="ok">●</span> WSL {wslDistro}</span>{:else}<span>WSL não encontrado</span>{/if}
    <span>{runningAgents} {runningAgents === 1 ? "agente rodando" : "agentes rodando"}</span>
    {#if waitingCount > 0}<span class="warn">{waitingCount} esperando você</span>{/if}
    <span class="mem" title="Processo da Raya + WebView2. Não conta os terminais.">
      {memory === null ? "" : `Raya usando ${memory} MB`}
    </span>
  </footer>

  {#if toast}
    <div class="toast" class:bad={toast.bad} role="status">{toast.text}</div>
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

<style>
  .shell {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .titlebar {
    height: 44px;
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
    gap: 8px;
    font-weight: 600;
    font-size: 14px;
  }
  .modes {
    display: flex;
    padding: 2px;
    border: 1px solid #2a2f37;
    border-radius: 8px;
    background: var(--raised);
  }
  .modes button {
    height: 26px;
    padding: 0 12px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--muted);
    font-size: 12px;
  }
  .modes button.on {
    background: #2a2f37;
    color: var(--text);
    font-weight: 500;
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
  .winctl {
    display: flex;
    height: 100%;
  }
  .winctl button {
    width: 46px;
    border: 0;
    background: transparent;
    color: var(--muted);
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
  }
  .side-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 12px 12px 6px 16px;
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
    padding: 12px 8px;
    color: var(--muted);
    line-height: 1.5;
  }
  .empty-side p {
    margin: 0 0 12px;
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
  }
  .project-toggle:hover {
    background: var(--raised);
  }
  .project-toggle svg {
    color: var(--muted);
    transition: transform 0.12s;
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
    border-radius: 8px;
    border: 1px solid transparent;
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
    border-radius: 8px;
    background: transparent;
  }
  .new-task:hover:not(:disabled) {
    border-color: var(--mint);
  }
  .kbd {
    font-size: 11px;
    color: var(--muted);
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
    border-radius: 8px 8px 0 0;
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
    display: inline-flex;
    align-items: center;
    justify-content: center;
    border: 0;
    border-radius: 5px;
    background: transparent;
    color: var(--muted);
  }
  .tab-x:hover {
    background: var(--raised);
    color: var(--text);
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
  .terms {
    position: relative;
    flex: 1;
    min-height: 0;
  }
  .welcome {
    max-width: 560px;
    margin: 12vh auto 0;
    padding: 0 24px;
    text-align: center;
  }
  .welcome h1 {
    margin: 0 0 12px;
    font-size: 24px;
    font-weight: 600;
  }
  .welcome p {
    margin: 0 0 20px;
    color: var(--muted);
    line-height: 1.6;
  }
  .welcome-actions {
    display: flex;
    justify-content: center;
    gap: 8px;
    margin-bottom: 20px;
  }
  .welcome-actions .btn {
    height: 40px;
  }
  .keys {
    font-size: 11px;
  }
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
    line-height: 1.5;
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
  .waiting-card {
    margin-top: auto;
    padding: 14px;
    border: 1px solid #3a3222;
    border-radius: 10px;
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
    background: var(--amber);
    color: var(--amber-ink);
    font-weight: 600;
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
  .toast {
    position: fixed;
    left: 50%;
    bottom: 44px;
    transform: translateX(-50%);
    max-width: 640px;
    padding: 10px 16px;
    border: 1px solid var(--line-2);
    border-radius: 10px;
    background: var(--panel-2);
    box-shadow: 0 10px 30px rgba(0, 0, 0, 0.5);
    font-size: 12px;
    line-height: 1.5;
    z-index: 60;
    user-select: text;
  }
  .toast.bad {
    border-color: #5a2a26;
    color: #f6c1bc;
  }
</style>
