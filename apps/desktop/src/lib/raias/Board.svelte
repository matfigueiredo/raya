<script lang="ts">
  // The Raias (lanes) board: one project's tasks in columns. Loaded only when the view opens.
  import { onMount, tick } from "svelte";
  import { agentLabel, locationLabel, type Column, type Project, type Status, type Task } from "../api";
  import { t } from "../i18n.svelte";
  import { tip } from "../tip";
  import { clock, since, useClock } from "./clock.svelte";

  interface Props {
    project: Project;
    projects: Project[];
    tasks: Task[];
    statuses: Record<string, Status>;
    selectedId: string | null;
    onProject: (id: string) => void;
    onOpen: (task: Task) => void;
    onMove: (task: Task, columnId: string) => void;
    onStart: (task: Task) => void;
    onStartNow: (task: Task) => void;
    onAddDraft: () => void;
    onNewTask: () => void;
    onEditColumns: () => void;
  }
  let { project, projects, tasks, statuses, selectedId, onProject, onOpen, onMove, onStart, onStartNow, onAddDraft, onNewTask, onEditColumns }: Props = $props();

  onMount(useClock);

  const DEFAULT: Column[] = [
    { id: "backlog", name: "", color: "#9aa3b2", rule: "note" },
    { id: "progress", name: "", color: "#9ec0f5", rule: "working" },
    { id: "waiting", name: "", color: "#f2b661", rule: "waiting" },
    { id: "review", name: "", color: "#7dd3a8", rule: "done" },
    { id: "done", name: "", color: "#6b7380", rule: null },
  ];
  let columns = $derived(project.board?.columns?.length ? project.board.columns : DEFAULT);
  const colName = (c: Column) => c.name || t(`raias.col.${c.id}` as never) || c.id;

  let mine = $derived(tasks.filter((tk) => tk.project_id === project.id));
  let byColumn = $derived.by(() => {
    const ids = new Set(columns.map((c) => c.id));
    const out: Record<string, Task[]> = {};
    for (const c of columns) out[c.id] = [];
    for (const tk of mine) {
      const col = tk.column && ids.has(tk.column) ? tk.column : columns[0].id;
      out[col].push(tk);
    }
    for (const id in out) out[id].sort((a, b) => (b.column_since ?? 0) - (a.column_since ?? 0));
    return out;
  });
  let running = $derived(mine.filter((tk) => statuses[tk.id] === "working").length);
  let workingCol = $derived(columns.find((c) => c.rule === "working")?.id ?? null);

  const statusOf = (tk: Task): Status => statuses[tk.id] ?? "idle";
  function ago(tk: Task) {
    const s = since(tk.column_since || tk.created_at, clock.now);
    return s.unit === "now" ? t("raias.now") : t("raias.here", { t: `${s.n} ${s.unit}` });
  }
  function prText(tk: Task): string | null {
    if (!project.git || tk.draft) return null;
    if (!tk.pr) return null;
    return t(`raias.pr.${tk.pr.state}` as never, { n: tk.pr.number });
  }

  // ---------- Moving cards: pointer drag (no library), the ⋯ menu, Alt+arrows ----------
  let drag = $state<{ id: string; title: string; x: number; y: number; dx: number; dy: number; w: number; over: string | null } | null>(null);
  let justDragged = false;
  let live = $state("");

  function moveTo(tk: Task, colId: string) {
    if (tk.column === colId) return;
    if (tk.draft && colId === workingCol) onStartNow(tk);
    else onMove(tk, colId);
    const col = columns.find((c) => c.id === colId);
    if (col) live = t("raias.moved", { col: colName(col) });
  }

  function pointerDown(e: PointerEvent, tk: Task) {
    if (e.button !== 0) return;
    const card = e.currentTarget as HTMLElement;
    const r = card.getBoundingClientRect();
    const sx = e.clientX;
    const sy = e.clientY;
    let rects: { id: string; r: DOMRect }[] = [];
    let frame = 0;
    const move = (ev: PointerEvent) => {
      if (!drag) {
        if (Math.abs(ev.clientX - sx) + Math.abs(ev.clientY - sy) < 5) return;
        card.setPointerCapture(e.pointerId);
        rects = [...document.querySelectorAll<HTMLElement>("[data-col]")].map((el) => ({ id: el.dataset.col!, r: el.getBoundingClientRect() }));
        drag = { id: tk.id, title: tk.title, x: ev.clientX, y: ev.clientY, dx: sx - r.left, dy: sy - r.top, w: r.width, over: null };
      }
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        if (!drag) return;
        drag.x = ev.clientX;
        drag.y = ev.clientY;
        drag.over = rects.find((c) => ev.clientX >= c.r.left && ev.clientX <= c.r.right)?.id ?? null;
      });
    };
    const end = (commit: boolean) => {
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      removeEventListener("keydown", key, true);
      cancelAnimationFrame(frame);
      if (drag) {
        justDragged = true;
        setTimeout(() => (justDragged = false));
        if (commit && drag.over) moveTo(tk, drag.over);
      }
      drag = null;
    };
    const up = () => end(true);
    const key = (ev: KeyboardEvent) => {
      if (ev.key === "Escape" && drag) {
        ev.preventDefault();
        ev.stopPropagation();
        end(false);
      }
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
    addEventListener("keydown", key, true);
  }

  function click(tk: Task) {
    if (justDragged) return;
    if (tk.draft) onStart(tk);
    else onOpen(tk);
  }

  async function cardKey(e: KeyboardEvent, tk: Task) {
    if (!e.altKey || (e.key !== "ArrowLeft" && e.key !== "ArrowRight")) return;
    e.preventDefault();
    const i = columns.findIndex((c) => c.id === (tk.column || columns[0].id));
    const next = columns[i + (e.key === "ArrowLeft" ? -1 : 1)];
    if (!next) return;
    moveTo(tk, next.id);
    await tick();
    document.querySelector<HTMLElement>(`[data-card="${tk.id}"] .card`)?.focus();
  }

  let menuFor = $state<string | null>(null);
  function closeMenu(e: PointerEvent) {
    if (!(e.target as HTMLElement).closest?.(".menu, .more")) menuFor = null;
  }
</script>

<svelte:window onpointerdown={closeMenu} />

<div class="board" class:dragging={!!drag}>
  <div class="head">
    <label class="proj">
      <span>{t("raias.project")}</span>
      <select value={project.id} onchange={(e) => onProject((e.currentTarget as HTMLSelectElement).value)}>
        {#each projects as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
      </select>
    </label>
    <span class="chip" class:wsl={project.location.kind === "wsl"}>{project.git ? locationLabel(project.location) : t("side.noGit")}</span>
    <span class="count">{mine.length === 1 ? t("raias.count1", { k: running }) : t("raias.count", { n: mine.length, k: running })}</span>
    <div class="head-actions">
      <button class="btn" onclick={onEditColumns}>{t("raias.editColumns")}</button>
      <button class="btn primary" onclick={onNewTask}>+ {t("side.newTask")}</button>
    </div>
  </div>

  <div class="cols">
    {#each columns as col (col.id)}
      {@const cards = byColumn[col.id] ?? []}
      <section class="col" class:over={drag?.over === col.id} data-col={col.id} aria-labelledby="col-{col.id}">
        <h2 id="col-{col.id}"><span class="cdot" style="background:{col.color}"></span>{colName(col)}<span class="n">{cards.length}</span></h2>
        <p class="rule">{t(`raias.ruleDesc.${col.rule ?? "manual"}` as never)}</p>
        <ol>
          {#each cards as tk (tk.id)}
            {@const st = statusOf(tk)}
            {@const pr = prText(tk)}
            <li data-card={tk.id} class:ghosted={drag?.id === tk.id}>
              <button class="card" class:draft={!!tk.draft} class:sel={tk.id === selectedId} aria-current={tk.id === selectedId} onpointerdown={(e) => pointerDown(e, tk)} onclick={() => click(tk)} onkeydown={(e) => cardKey(e, tk)}>
                <span class="title">{tk.title}</span>
                <span class="branch mono">{tk.draft ? t("raias.noBranch") : project.git ? tk.branch : t("raias.inFolder")}</span>
                <span class="st"><span class="dot {tk.draft ? 'idle' : st}"></span>{agentLabel[tk.agent]} · {tk.draft ? t("raias.notStarted") : t(`status.${st}`)}</span>
                <span class="foot"><span>{ago(tk)}</span>{#if pr}<span class="pr {tk.pr?.state}">{pr}</span>{/if}</span>
              </button>
              <button class="more" aria-label={t("raias.moveTo")} use:tip={t("raias.moveTo")} aria-haspopup="menu" aria-expanded={menuFor === tk.id} onclick={() => (menuFor = menuFor === tk.id ? null : tk.id)}>⋯</button>
              {#if menuFor === tk.id}
                <div class="menu" role="menu">
                  {#if tk.draft}<button role="menuitem" class="strong" onclick={() => ((menuFor = null), onStart(tk))}>{t("raias.start")}</button>{/if}
                  {#each columns.filter((c) => c.id !== (tk.column || columns[0].id)) as c (c.id)}
                    <button role="menuitem" onclick={() => ((menuFor = null), moveTo(tk, c.id))}><span class="cdot" style="background:{c.color}"></span>{colName(c)}</button>
                  {/each}
                </div>
              {/if}
            </li>
          {:else}
            <li class="empty">{t("raias.nothing")}</li>
          {/each}
        </ol>
        {#if col.rule === "note"}
          <button class="add" onclick={onAddDraft}>+ {t("raias.addDraft")}</button>
        {/if}
      </section>
    {/each}
  </div>

  {#if drag}
    <div class="ghost" style="width:{drag.w}px;transform:translate({drag.x - drag.dx}px,{drag.y - drag.dy}px)" aria-hidden="true">{drag.title}</div>
  {/if}
  <div class="sr" aria-live="polite">{live}</div>
</div>

<style>
  .board {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px 18px 18px;
    background: var(--bg);
    overflow: hidden;
  }
  .board.dragging {
    cursor: grabbing;
    user-select: none;
  }
  .head {
    display: flex;
    align-items: center;
    gap: 12px;
    flex-wrap: wrap;
  }
  .proj {
    display: flex;
    align-items: center;
    gap: 8px;
    color: var(--muted);
    font-size: 12px;
  }
  .proj select {
    padding: 5px 26px 5px 10px;
    border: 1px solid var(--line-2);
    border-radius: 8px;
    background: var(--raised);
    color: var(--text);
    font: inherit;
    font-size: 14px;
    font-weight: 600;
  }
  .chip {
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--blue-bg);
    color: var(--blue-text);
    font-size: 11px;
    font-weight: 600;
  }
  .chip.wsl {
    background: var(--mint-bg);
    color: var(--mint);
  }
  .count {
    color: var(--muted);
    font-size: 12.5px;
  }
  .head-actions {
    margin-left: auto;
    display: flex;
    gap: 8px;
  }
  .cols {
    flex: 1;
    min-height: 0;
    display: flex;
    gap: 10px;
    overflow-x: auto;
  }
  .col {
    flex: 1 1 0;
    min-width: 176px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 10px;
    border: 1px solid var(--line);
    border-radius: 12px;
    background: var(--panel);
    min-height: 0;
    transition: border-color 120ms var(--ease), background-color 120ms var(--ease);
  }
  .col.over {
    border-color: #3a5a48;
    background: #121a16;
  }
  h2 {
    display: flex;
    align-items: center;
    gap: 8px;
    margin: 0;
    padding: 2px 4px;
    font-size: 13px;
    font-weight: 600;
  }
  .cdot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    flex-shrink: 0;
  }
  .n {
    color: var(--muted);
    font-weight: 500;
    font-size: 12px;
  }
  .rule {
    margin: 0;
    padding: 0 4px 4px;
    color: var(--muted);
    font-size: 11px;
    line-height: 1.4;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 8px;
    overflow-y: auto;
    min-height: 0;
  }
  li {
    position: relative;
  }
  li.ghosted {
    opacity: 0.35;
  }
  .card {
    display: flex;
    flex-direction: column;
    gap: 6px;
    width: 100%;
    padding: 10px 30px 10px 10px;
    border: 1px solid var(--line-2);
    border-radius: 9px;
    background: var(--raised);
    color: var(--text-2);
    text-align: left;
    font: inherit;
    cursor: pointer;
    touch-action: none;
  }
  .card:hover {
    border-color: #4a5260;
  }
  .card.sel {
    border-color: var(--mint);
  }
  .card.draft {
    border-style: dashed;
    background: transparent;
  }
  .title {
    color: var(--text);
    font-size: 13px;
    font-weight: 600;
    line-height: 1.35;
  }
  .branch {
    font-size: 11px;
    color: var(--muted);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .st {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
  }
  .foot {
    display: flex;
    justify-content: space-between;
    gap: 6px;
    font-size: 11px;
    color: var(--muted);
    white-space: nowrap;
  }
  .pr {
    padding: 0 6px;
    border-radius: 5px;
    background: var(--blue-bg);
    color: var(--blue-text);
  }
  .pr.merged {
    background: var(--mint-bg);
    color: var(--mint);
  }
  .pr.closed,
  .pr.none {
    background: transparent;
    color: var(--muted);
  }
  .more {
    position: absolute;
    top: 6px;
    right: 4px;
    width: 24px;
    height: 24px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--muted);
    font-size: 14px;
    line-height: 1;
    cursor: pointer;
  }
  .more:hover,
  .more[aria-expanded="true"] {
    background: #2a2f37;
    color: var(--text);
  }
  .menu {
    position: absolute;
    top: 32px;
    right: 4px;
    z-index: 5;
    min-width: 170px;
    padding: 4px;
    border: 1px solid var(--line-2);
    border-radius: 9px;
    background: var(--panel-2);
    box-shadow: 0 14px 30px -12px rgba(0, 0, 0, 0.8);
    display: flex;
    flex-direction: column;
  }
  .menu button {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 9px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--text-2);
    font: inherit;
    font-size: 12.5px;
    text-align: left;
    cursor: pointer;
  }
  .menu button:hover,
  .menu button:focus-visible {
    background: var(--raised);
    color: var(--text);
  }
  .menu .strong {
    color: var(--mint);
    font-weight: 600;
  }
  .empty {
    padding: 14px 6px;
    color: #6b7380;
    font-size: 12px;
    text-align: center;
  }
  .add {
    padding: 8px;
    border: 1px dashed var(--line-2);
    border-radius: 9px;
    background: transparent;
    color: var(--muted);
    font: inherit;
    font-size: 12px;
    text-align: left;
    cursor: pointer;
  }
  .add:hover {
    color: var(--text);
    border-color: #4a5260;
  }
  .ghost {
    position: fixed;
    left: 0;
    top: 0;
    z-index: 50;
    padding: 10px;
    border: 1px solid var(--mint);
    border-radius: 9px;
    background: var(--raised);
    color: var(--text);
    font-size: 13px;
    font-weight: 600;
    pointer-events: none;
    box-shadow: 0 18px 40px -14px rgba(0, 0, 0, 0.9);
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
</style>
