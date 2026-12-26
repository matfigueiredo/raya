<script lang="ts">
  // The Raias (lanes) board: one project's tasks in columns. Loaded only when the view opens.
  import { onMount, tick } from "svelte";
  import { agentLabel, baseName, hasGit, type Column, type Deals, type Plan, type Project, type Status, type Task } from "../api";
  import { t, taskName } from "../i18n.svelte";
  import { tip } from "../tip";
  import { brief } from "../plan/brief";
  import { line as dealLine } from "../plan/deals";
  import Talk, { type TalkState } from "../plan/Talk.svelte";
  import { clock, since, useClock } from "./clock.svelte";

  interface Props {
    project: Project;
    tasks: Task[];
    plans: Plan[];
    deals: Deals;
    onDeals: () => void;
    statuses: Record<string, Status>;
    /** Task id → new commits on the base branch that the task does not have yet. */
    behind?: Record<string, number>;
    /** What is being written on the board. The app keeps it, so leaving the board loses nothing. */
    text: string;
    /** The microphone, which writes in the same field. */
    talk: TalkState;
    onTalk: () => void;
    onAsk: () => void;
    onTerminal: () => void;
    onOpen: (task: Task) => void;
    onMove: (task: Task, columnId: string) => void;
    onStart: (task: Task) => void;
    onStartNow: (task: Task) => void;
    onAddDraft: () => void;
    onEditColumns: () => void;
    onStopWaiting?: (task: Task) => void;
  }
  let { project, tasks, plans, deals, onDeals, statuses, behind = {}, text = $bindable(), talk, onTalk, onAsk, onTerminal, onOpen, onMove, onStart, onStartNow, onAddDraft, onEditColumns, onStopWaiting }: Props = $props();
  /** How many cards wait for each task. */
  let waiters = $derived.by(() => {
    const n: Record<string, number> = {};
    for (const tk of tasks) if (tk.after) n[tk.after.task] = (n[tk.after.task] ?? 0) + 1;
    return n;
  });
  let agreed = $derived(dealLine(deals, project.id));
  const titleOf = (id: string) => taskName(tasks.find((x) => x.id === id));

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
  let workingCol = $derived(columns.find((c) => c.rule === "working")?.id ?? null);

  const statusOf = (tk: Task): Status => statuses[tk.id] ?? "idle";
  function ago(tk: Task) {
    const s = since(tk.column_since || tk.created_at, clock.now);
    return s.unit === "now" ? t("raias.now") : t("raias.here", { t: `${s.n} ${s.unit}` });
  }
  function prText(tk: Task): string | null {
    if (!hasGit(project) || tk.draft) return null;
    if (!tk.pr) return null;
    return t(`raias.pr.${tk.pr.state}` as never, { n: tk.pr.number });
  }

  // ---------- Moving cards: pointer drag (no library), the ⋯ menu, Alt+arrows ----------
  let drag = $state<{ id: string; title: string; x: number; y: number; dx: number; dy: number; w: number; over: string | null } | null>(null);
  let justDragged = false;
  let live = $state("");

  /** A jotted-down task can sit in Backlog or a manual column, or be started; nothing else. */
  const draftCanGo = (c: Column) => !c.rule || c.rule === "note" || c.rule === "working";

  function moveTo(tk: Task, colId: string) {
    const col = columns.find((c) => c.id === colId);
    if (!col || (tk.column || columns[0].id) === colId) return;
    if (tk.draft && !draftCanGo(col)) return;
    if (tk.draft && colId === workingCol) onStartNow(tk);
    else onMove(tk, colId);
    live = t("raias.moved", { col: colName(col) });
  }

  /** The column under a point, as the user sees it: one hidden under the side panel does not count. */
  const colAt = (x: number, y: number) => (document.elementFromPoint(x, y) as HTMLElement | null)?.closest<HTMLElement>("[data-col]")?.dataset.col ?? null;

  function pointerDown(e: PointerEvent, tk: Task) {
    if (e.button !== 0) return;
    const card = e.currentTarget as HTMLElement;
    const r = card.getBoundingClientRect();
    const sx = e.clientX;
    const sy = e.clientY;
    let frame = 0;
    let last = e;
    const move = (ev: PointerEvent) => {
      last = ev;
      if (!drag) {
        if (Math.abs(ev.clientX - sx) + Math.abs(ev.clientY - sy) < 5) return;
        try {
          card.setPointerCapture(e.pointerId);
        } catch {}
        drag = { id: tk.id, title: taskName(tk), x: ev.clientX, y: ev.clientY, dx: sx - r.left, dy: sy - r.top, w: r.width, over: null };
      }
      if (frame) return;
      frame = requestAnimationFrame(() => {
        frame = 0;
        if (!drag) return;
        drag.x = last.clientX;
        drag.y = last.clientY;
        drag.over = colAt(last.clientX, last.clientY);
      });
    };
    const end = (target: string | null, pointerStillDown = false) => {
      removeEventListener("pointermove", move);
      removeEventListener("pointerup", up);
      removeEventListener("pointercancel", cancel);
      removeEventListener("keydown", key, true);
      cancelAnimationFrame(frame);
      if (drag) {
        // The click that follows a drag must not open the card. After Esc the button is
        // still down, so the guard stays until it is released.
        justDragged = true;
        const clear = () => setTimeout(() => (justDragged = false));
        if (pointerStillDown) addEventListener("pointerup", clear, { once: true });
        else clear();
        try {
          card.releasePointerCapture(e.pointerId);
        } catch {}
        if (target) moveTo(tk, target);
      }
      drag = null;
    };
    const up = (ev: PointerEvent) => end(drag ? colAt(ev.clientX, ev.clientY) : null);
    const cancel = () => end(null);
    const key = (ev: KeyboardEvent) => {
      if (ev.key === "Escape" && drag) {
        ev.preventDefault();
        ev.stopPropagation();
        end(null, true);
      }
    };
    addEventListener("pointermove", move);
    addEventListener("pointerup", up);
    addEventListener("pointercancel", cancel);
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

  // The "Mover para" menu is placed on the window (not inside the scrolling column), so it is never clipped.
  let menuFor = $state<string | null>(null);
  let menuPos = $state({ x: 0, y: 0 });
  let menuBtn: HTMLElement | null = null;
  async function toggleMenu(e: MouseEvent, tk: Task) {
    if (menuFor === tk.id) return closeMenu();
    menuBtn = e.currentTarget as HTMLElement;
    const r = menuBtn.getBoundingClientRect();
    const count = menuCols(tk).length + (tk.draft ? 1 : 0);
    const w = 190;
    const h = count * 32 + 10;
    menuPos = { x: Math.max(8, Math.min(r.right - w, innerWidth - w - 8)), y: r.bottom + 4 + h > innerHeight - 8 ? Math.max(8, r.top - h - 4) : r.bottom + 4 };
    menuFor = tk.id;
    await tick();
    document.querySelector<HTMLElement>(".lane-menu button")?.focus();
  }
  function closeMenu(refocus = false) {
    menuFor = null;
    if (refocus) menuBtn?.focus();
  }
  const menuCols = (tk: Task) => columns.filter((c) => c.id !== (tk.column || columns[0].id) && (!tk.draft || (draftCanGo(c) && c.rule !== "working")));
  async function menuMove(tk: Task, colId: string) {
    closeMenu();
    moveTo(tk, colId);
    await tick();
    document.querySelector<HTMLElement>(`[data-card="${tk.id}"] .card`)?.focus();
  }
  function menuKey(e: KeyboardEvent) {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closeMenu(true);
    } else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const items = [...document.querySelectorAll<HTMLElement>(".lane-menu button")];
      const i = items.indexOf(document.activeElement as HTMLElement);
      items[(i + (e.key === "ArrowDown" ? 1 : -1) + items.length) % items.length]?.focus();
    }
  }
  function outside(e: PointerEvent) {
    if (menuFor && !(e.target as HTMLElement).closest?.(".lane-menu, .more")) closeMenu();
  }
</script>

<svelte:window onpointerdown={outside} onresize={() => closeMenu()} />

<div class="board" class:dragging={!!drag}>
  <form
    class="ask"
    onsubmit={(e) => {
      e.preventDefault();
      if (text.trim()) onAsk();
    }}
  >
    <label for="ask">{t("ask.what")}</label>
    <textarea
      id="ask"
      rows="2"
      bind:value={text}
      placeholder={t("ask.placeholder")}
      onkeydown={(e) => {
        // Shift+Enter is a new line; an Enter that confirms an accent is not a send.
        if (e.key !== "Enter" || e.shiftKey || e.isComposing) return;
        e.preventDefault();
        if (text.trim()) onAsk();
      }}></textarea>
    <div class="ask-row">
      <Talk {talk} {onTalk} />
      <button type="button" class="btn" use:tip={`${t("ask.terminalTip")} · Ctrl+Shift+T`} onclick={onTerminal}><span class="mono" aria-hidden="true">&gt;_</span>{t("ask.terminal")}</button>
      <button type="submit" class="btn primary go" disabled={!text.trim()}>{t("ask.go")}</button>
    </div>
  </form>

  {#if agreed}
    <button type="button" class="agreed" onclick={onDeals}>
      <span>{agreed.n === 1 ? t("deals.count1") : t("deals.count", { n: agreed.n })}</span>
      <span class="says {agreed.key}" role="status">{agreed.key === "broken" ? (agreed.k === 1 ? t("deals.broken1") : t("deals.broken", { n: agreed.k })) : agreed.key === "waits" ? t("deals.waits", { n: agreed.k }) : agreed.key === "checking" ? t("deals.checking") : ""}</span>
    </button>
  {/if}

  <div class="head">
    <h1>{t("board.tasks")}</h1>
    <button class="btn ghost" onclick={onEditColumns}>{t("raias.editColumns")}</button>
  </div>

  <div class="cols">
    {#each columns as col (col.id)}
      {@const cards = byColumn[col.id] ?? []}
      <section class="col" class:over={drag?.over === col.id} data-col={col.id} aria-labelledby="col-{col.id}">
        <h2 id="col-{col.id}" use:tip={t(`raias.ruleDesc.${col.rule ?? "manual"}` as never)}><span class="cdot" style="background:{col.color}"></span>{colName(col)}<span class="n">{cards.length}</span></h2>
        <ol onscroll={() => closeMenu()}>
          {#each cards as tk (tk.id)}
            {@const st = statusOf(tk)}
            {@const pr = prText(tk)}
            {@const plan = plans.find((p) => p.lead === tk.id)}
            {@const line = plan ? brief(plan, baseName(project, t("base.word")), st !== "working") : null}
            <li data-card={tk.id} class:ghosted={drag?.id === tk.id}>
              <button class="card" class:draft={!!tk.draft} onpointerdown={(e) => pointerDown(e, tk)} onclick={() => click(tk)} onkeydown={(e) => cardKey(e, tk)}>
                <span class="title">{taskName(tk)}</span>
                {#if tk.draft}
                  <!-- A task only written down has no branch, agent or status to tell. -->
                {:else if plan?.skill === "mergulho"}
                  <!-- It only plans: the branches are its tasks'. -->
                {:else if tk.in_project && hasGit(project) && tk.branch}
                  <span class="branch mono" title={t("raias.inFolder")}><svg class="here" width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.2" stroke-linejoin="round" aria-label={t("raias.inFolder")}><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>{tk.branch}</span>
                {:else}
                  <span class="branch mono">{!hasGit(project) || (tk.in_project && !tk.branch) ? t("raias.inFolder") : tk.branch}</span>
                {/if}
                {#if tk.after}
                  <span class="tchip wait" use:tip={t("raias.waitsFor", { task: titleOf(tk.after.task) })}>
                    <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><circle cx="12" cy="12" r="9" /><path d="M12 7v5l3 2" /></svg>
                    <span>{t("raias.waitsFor", { task: titleOf(tk.after.task) })}</span>
                  </span>
                {:else if !tk.draft && behind[tk.id]}
                  <span class="tchip behind" use:tip={behind[tk.id] === 1 ? t("base.behind1", { base: baseName(project, t("base.word")) }) : t("base.behindN", { n: behind[tk.id], base: baseName(project, t("base.word")) })}>
                    <svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 19V5m-6 6 6-6 6 6" /></svg>
                    <span>{baseName(project, t("base.word"))} +{behind[tk.id]}</span>
                  </span>
                {/if}
                {#if line}<span class="st" class:waits={line.warn}>{line.text}</span>{:else if !tk.draft}<span class="st" class:waits={st === "waiting"}><span class="dot {st}"></span>{agentLabel[tk.agent]} · {t(`status.${st}`)}</span>{/if}
                <span class="foot"><span>{ago(tk)}</span>{#if waiters[tk.id]}<span class="pr waiting">{waiters[tk.id] === 1 ? t("raias.waiting1") : t("raias.waitingN", { n: waiters[tk.id] })}</span>{:else if pr}<span class="pr {tk.pr?.state}">{pr}</span>{/if}</span>
              </button>
              <button class="more" aria-label={t("raias.moveTo")} use:tip={t("raias.moveTo")} aria-haspopup="menu" aria-expanded={menuFor === tk.id} onclick={(e) => toggleMenu(e, tk)}>⋯</button>
              {#if menuFor === tk.id}
                <div class="menu lane-menu" role="menu" tabindex="-1" style="left:{menuPos.x}px;top:{menuPos.y}px" onkeydown={menuKey}>
                  {#if tk.draft}<button role="menuitem" class="strong" onclick={() => (closeMenu(), onStart(tk))}>{t("raias.start")}</button>{/if}
                  {#if tk.after && onStopWaiting}<button role="menuitem" onclick={() => (closeMenu(), onStopWaiting(tk))}>{t("raias.stopWaiting")}</button>{/if}
                  {#if tk.draft || (tk.after && onStopWaiting)}<div class="msep" role="separator"></div>{/if}
                  {#each menuCols(tk) as c (c.id)}
                    <button role="menuitem" onclick={() => menuMove(tk, c.id)}><span class="cdot" style="background:{c.color}"></span>{colName(c)}</button>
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
    <div class="dragged" style="width:{drag.w}px;transform:translate({drag.x - drag.dx}px,{drag.y - drag.dy}px)" aria-hidden="true">{drag.title}</div>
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
    justify-content: space-between;
  }
  h1 {
    margin: 0;
    font-size: 14px;
    font-weight: 600;
  }
  .ask {
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 100%;
    max-width: 760px;
  }
  .ask label {
    font-size: 15px;
    font-weight: 600;
  }
  .ask textarea {
    padding: 10px 12px;
    border: 1px solid var(--line-2);
    border-radius: 10px;
    background: var(--raised);
    color: var(--text);
    font: inherit;
    font-size: 14px;
    line-height: 1.5;
    resize: none;
    /* Grows with the text, up to a few lines; then it scrolls. */
    field-sizing: content;
    min-height: 64px;
    max-height: 160px;
  }
  .ask textarea:focus-visible {
    outline: none;
    border-color: var(--mint);
  }
  .ask-row {
    display: flex;
    gap: 8px;
  }
  .ask-row .btn {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
  }
  /* The widest of its labels fits, so recording does not push the buttons beside it. */
  .go {
    margin-left: auto;
  }
  .agreed {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    width: 100%;
    max-width: 760px;
    box-sizing: border-box;
    min-height: 40px;
    padding: 8px 12px;
    border: 1px solid var(--line-2);
    border-radius: 10px;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: 13px;
    text-align: left;
    cursor: pointer;
  }
  .agreed:hover {
    background: var(--raised);
  }
  .says {
    color: var(--muted);
  }
  .says.broken {
    color: var(--red);
  }
  .says.waits {
    color: var(--amber);
  }
  .cols {
    /* The cards' edge lines up with the title and the box above. */
    margin: 0 -4px;
    flex: 1;
    min-height: 0;
    display: flex;
    gap: 14px;
    overflow-x: auto;
  }
  .col {
    flex: 1 1 0;
    min-width: 176px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 4px;
    border-radius: 12px;
    min-height: 0;
    transition: background-color 120ms var(--ease);
  }
  .col.over {
    background: var(--raised);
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
  }
  .card:hover {
    border-color: #4a5260;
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
  .branch .here {
    margin-right: 5px;
    vertical-align: -1px;
    color: var(--mint);
  }
  .st {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 11.5px;
  }
  .st.waits {
    color: var(--amber);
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
  /* A card's one-line chips: same size as the PR chip in its footer. */
  .msep {
    height: 1px;
    margin: 4px 0;
    background: var(--line);
  }
  .tchip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    align-self: flex-start;
    max-width: 100%;
    min-width: 0;
    padding: 1px 6px;
    border-radius: 5px;
    font-size: 11px;
  }
  .tchip span {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tchip svg {
    flex-shrink: 0;
  }
  .tchip.behind {
    background: var(--blue-bg);
    color: var(--blue-text);
  }
  .tchip.wait {
    background: #221c12;
    color: var(--amber);
  }
  .pr.waiting {
    background: #221c12;
    color: var(--amber);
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
    position: fixed;
    z-index: 60;
    width: 190px;
    box-sizing: border-box;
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
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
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
  .dragged {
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
