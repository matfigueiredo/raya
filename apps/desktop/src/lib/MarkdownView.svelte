<script module lang="ts">
  /** Each open note's "save now" and "hold saves", by its tab: renaming one saves its words
   *  first and keeps it from writing to the old name until the new one is in place. */
  const notes = new Map<string, { save: () => Promise<void>; hold: (on: boolean) => void }>();
  /** Saves now what was typed in every open note. */
  export async function saveNotes(): Promise<void> {
    await Promise.all([...notes.values()].map((n) => n.save()));
  }
  export async function whileRenaming<T>(tabId: string, rename: () => Promise<T>): Promise<T> {
    const n = notes.get(tabId);
    await n?.save();
    n?.hold(true);
    try {
      return await rename();
    } finally {
      n?.hold(false);
    }
  }
</script>

<script lang="ts">
  import { onMount, tick } from "svelte";
  import { api } from "./api";
  import { t } from "./i18n.svelte";
  import { tip } from "./tip";
  import { renderMarkdown, highlightMarkdown, toggleTask } from "./markdown";

  interface Props {
    tabId: string;
    projectId: string;
    taskId: string | null;
    name: string;
    /** Where the file is, as the task's terminal names it. */
    path: string;
    /** Made by this tab: closed with nothing in it, the file goes away. */
    fresh: boolean;
    visible: boolean;
    focus: boolean;
    refocus: number;
    onError: (code: unknown) => void;
  }
  let { tabId, projectId, taskId, name, path, fresh, visible, focus, refocus, onError }: Props = $props();

  let text = $state("");
  let loaded = $state(false);
  let mode = $state<"edit" | "view">("edit");
  let phase = $state<"saved" | "saving" | "failed" | "conflict">("saved");
  let dirty = false;
  /** Saves wait while the file is being renamed. */
  let held = false;
  /** When the file was written, as last seen: a save checks nobody wrote it since. */
  let stamp: string | null = null;
  /** Counts edits, so a slow read never puts back text older than what was typed. */
  let version = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let area = $state<HTMLTextAreaElement>();
  let viewEl = $state<HTMLElement>();
  /** What is on disk, as far as this tab knows: a write in flight is not lost to a reload. */
  let writing: Promise<void> = Promise.resolve();

  const html = $derived(mode === "view" ? renderMarkdown(text) : "");
  const marked = $derived(mode === "edit" ? highlightMarkdown(text) : "");

  async function load() {
    try {
      const r = await api.mdRead(projectId, taskId, name);
      text = r.text;
      stamp = r.stamp;
      loaded = true;
    } catch (e) {
      onError(e);
    }
  }

  /** Takes the file as it is on disk, unless there are words not saved yet (or `force`). */
  async function reload(force = false) {
    if (!loaded || (!force && (dirty || held))) return;
    const before = version;
    await writing;
    try {
      const r = await api.mdRead(projectId, taskId, name);
      if (force || (version === before && !dirty)) {
        text = r.text;
        stamp = r.stamp;
        dirty = false;
        phase = "saved";
      }
    } catch {
      // Gone or unreadable: the next save says so.
    }
  }

  function changed() {
    version++;
    dirty = true;
    phase = "saving";
    clearTimeout(timer);
    timer = setTimeout(save, 1000);
  }

  function save(force = false): Promise<void> {
    clearTimeout(timer);
    if (held) {
      timer = setTimeout(save, 300);
      return writing;
    }
    if (!dirty || !loaded || (phase === "conflict" && !force)) return writing;
    dirty = false;
    const body = text;
    const target = name;
    phase = "saving";
    writing = writing
      .then(() => api.mdWrite(projectId, taskId, target, body, force ? null : stamp))
      .then((s) => {
        stamp = s;
        if (!dirty) phase = "saved";
      })
      .catch((e) => {
        dirty = true;
        if (String(e).trim() === "MD_CHANGED") phase = "conflict";
        else {
          phase = "failed";
          onError(e);
        }
      });
    return writing;
  }

  // Shown again with nothing unsaved: the agent may have written to it meanwhile.
  let wasVisible = false;
  $effect(() => {
    const v = visible;
    if (v && !wasVisible) reload();
    wasVisible = v;
  });

  $effect(() => {
    void refocus;
    if (focus && visible && mode === "edit") tick().then(() => area?.focus({ preventScroll: true }));
  });

  /** Replaces the selection, keeping the editor's own undo. */
  function insert(s: string, selectFrom?: number, selectTo?: number) {
    if (!area) return;
    area.focus();
    const start = area.selectionStart;
    if (!document.execCommand("insertText", false, s)) {
      area.setRangeText(s, area.selectionStart, area.selectionEnd, "end");
      text = area.value;
    }
    if (selectFrom !== undefined) area.setSelectionRange(start + selectFrom, start + (selectTo ?? selectFrom));
    changed();
  }

  function wrap(mark: string, empty: string) {
    if (!area) return;
    const sel = text.slice(area.selectionStart, area.selectionEnd) || empty;
    insert(`${mark}${sel}${mark}`, mark.length, mark.length + sel.length);
  }

  /** Puts `prefix` in front of the current line (or takes it away when it is there). */
  function linePrefix(prefix: string) {
    if (!area) return;
    const at = area.selectionStart;
    const from = text.lastIndexOf("\n", at - 1) + 1;
    const line = text.slice(from, text.indexOf("\n", at) < 0 ? text.length : text.indexOf("\n", at));
    area.setSelectionRange(from, from + line.length);
    const had = line.startsWith(prefix);
    const bare = line.replace(/^(#{1,6}\s+|\s*(?:[-*+]|\d+[.)])\s+(?:\[[ xX]\]\s+)?)/, "");
    insert(had ? bare : prefix + bare);
  }

  function link() {
    if (!area) return;
    const sel = text.slice(area.selectionStart, area.selectionEnd) || t("md.linkText");
    insert(`[${sel}](https://)`, sel.length + 3, sel.length + 11);
  }

  function setMode(m: "edit" | "view") {
    mode = m;
    if (m === "edit") tick().then(() => area?.focus());
  }

  function onKey(e: KeyboardEvent) {
    const k = e.key.toLowerCase();
    if (e.ctrlKey && !e.shiftKey && !e.altKey) {
      if (k === "s") save();
      else if (k === "e") setMode(mode === "edit" ? "view" : "edit");
      else if (k === "b" && mode === "edit") wrap("**", t("md.bold"));
      else if (k === "i" && mode === "edit") wrap("*", t("md.italic"));
      else return;
      e.preventDefault();
      e.stopPropagation();
      return;
    }
    // Enter in a list starts the next item; Enter on an empty item ends the list.
    if (e.key === "Enter" && !e.isComposing && !e.shiftKey && !e.ctrlKey && area && area.selectionStart === area.selectionEnd) {
      const at = area.selectionStart;
      const from = text.lastIndexOf("\n", at - 1) + 1;
      const m = text.slice(from, at).match(/^(\s*)([-*+]|(\d+)([.)]))(\s+)(\[[ xX]\]\s+)?(.*)$/);
      if (!m) return;
      e.preventDefault();
      if (!m[7].trim() && text.slice(at, text.indexOf("\n", at) < 0 ? undefined : text.indexOf("\n", at)).trim() === "") {
        area.setSelectionRange(from, at);
        insert("");
        return;
      }
      const bullet = m[3] ? `${+m[3] + 1}${m[4]}` : m[2];
      insert(`\n${m[1]}${bullet}${m[5]}${m[6] ? "[ ] " : ""}`);
    } else if (e.key === "Tab" && !e.shiftKey && area) {
      e.preventDefault();
      insert("  ");
    }
  }

  function onViewClick(e: MouseEvent) {
    const el = e.target as HTMLElement;
    const box = el.closest<HTMLInputElement>("input[data-line]");
    if (box) {
      text = toggleTask(text, +box.dataset.line!);
      changed();
      return;
    }
    const a = el.closest<HTMLAnchorElement>("a[data-url]");
    if (a) {
      e.preventDefault();
      api.openUrl(a.dataset.url!).catch(onError);
    }
  }

  // The voice button and files dropped on the note type here, as they do in a terminal.
  function onPaste(e: Event) {
    const { id, text: s } = (e as CustomEvent<{ id: string; text: string }>).detail;
    if (id !== tabId) return;
    if (mode !== "edit") setMode("edit");
    tick().then(() => insert(s));
  }

  // Back to the window: the agent may have written the note meanwhile.
  const onFocus = () => visible && reload();

  onMount(() => {
    load();
    notes.set(tabId, { save: () => save(), hold: (on) => (held = on) });
    window.addEventListener("raya:paste", onPaste);
    window.addEventListener("focus", onFocus);
    return () => {
      notes.delete(tabId);
      window.removeEventListener("raya:paste", onPaste);
      window.removeEventListener("focus", onFocus);
      const done = save();
      if (fresh) done.then(() => api.mdDiscardIfEmpty(projectId, taskId, name).catch(() => {}));
    };
  });
</script>

<div class="note" role="presentation" onkeydown={onKey}>
  <div class="bar">
    <span class="file mono" use:tip={path}><bdi>{path}</bdi></span>
    {#if phase === "conflict"}
      <span class="state conflict">{t("md.changed")}</span>
      <button type="button" class="btn small" onclick={() => reload(true)}>{t("md.reload")}</button>
      <button type="button" class="btn small" onclick={() => save(true)}>{t("md.keepMine")}</button>
    {:else}
      <span class="state {phase}">{phase === "saved" ? t("md.saved") : phase === "saving" ? t("md.saving") : t("md.failed")}</span>
    {/if}
    {#if mode === "edit"}
      <div class="tools" role="toolbar" aria-label={t("md.tools")}>
        <button type="button" aria-label={t("md.heading")} use:tip={t("md.heading")} onclick={() => linePrefix("## ")}>H</button>
        <button type="button" aria-label={t("md.bold")} use:tip={`${t("md.bold")} · Ctrl+B`} onclick={() => wrap("**", t("md.bold"))}><b>B</b></button>
        <button type="button" aria-label={t("md.italic")} use:tip={`${t("md.italic")} · Ctrl+I`} onclick={() => wrap("*", t("md.italic"))}><i>I</i></button>
        <button type="button" aria-label={t("md.list")} use:tip={t("md.list")} onclick={() => linePrefix("- ")}>
          <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M6 4h8M6 8h8M6 12h8" /><circle cx="2.5" cy="4" r=".6" fill="currentColor" /><circle cx="2.5" cy="8" r=".6" fill="currentColor" /><circle cx="2.5" cy="12" r=".6" fill="currentColor" /></svg>
        </button>
        <button type="button" aria-label={t("md.task")} use:tip={t("md.task")} onclick={() => linePrefix("- [ ] ")}>
          <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="2" width="12" height="12" rx="3" /><path d="m5.2 8.2 1.9 1.9 3.8-4" /></svg>
        </button>
        <button type="button" class="mono" aria-label={t("md.code")} use:tip={t("md.code")} onclick={() => wrap("`", "code")}>&lt;/&gt;</button>
        <button type="button" aria-label={t("md.link")} use:tip={t("md.link")} onclick={link}>
          <svg width="15" height="15" viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"><path d="M6.5 9.5a3 3 0 0 0 4.2 0l2.1-2.1a3 3 0 0 0-4.2-4.2l-.8.8M9.5 6.5a3 3 0 0 0-4.2 0L3.2 8.6a3 3 0 0 0 4.2 4.2l.8-.8" /></svg>
        </button>
      </div>
    {/if}
    <div class="seg" role="tablist" aria-label={t("md.mode")}>
      <button type="button" role="tab" aria-selected={mode === "edit"} onclick={() => setMode("edit")}>{t("md.edit")}</button>
      <button type="button" role="tab" aria-selected={mode === "view"} onclick={() => setMode("view")}>{t("md.view")}</button>
    </div>
    <kbd class="mono">Ctrl+E</kbd>
  </div>
  <div class="scroll">
    {#if mode === "edit"}
      <div class="stack">
        <pre class="mono marks" aria-hidden="true">{@html marked}</pre>
        <textarea
          bind:this={area}
          bind:value={text}
          class="mono"
          spellcheck="false"
          aria-label={name}
          placeholder={loaded ? t("md.placeholder") : ""}
          oninput={changed}
          onblur={() => save()}
        ></textarea>
      </div>
    {:else}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
      <article class="md" bind:this={viewEl} onclick={onViewClick}>
        {#if text.trim()}{@html html}{:else}<p class="empty">{t("md.emptyView")}</p>{/if}
      </article>
    {/if}
  </div>
</div>

<style>
  .note {
    position: absolute;
    inset: 0;
    container-type: inline-size;
    display: grid;
    grid-template-rows: auto minmax(0, 1fr);
    background: var(--term);
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 40px;
    padding: 4px 12px;
    border-bottom: 1px solid var(--line);
    color: var(--muted);
    font-size: 12px;
    min-width: 0;
  }
  .file {
    font-size: 12px;
    color: var(--text-2);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
    min-width: 40px;
    direction: rtl;
    text-align: left;
  }
  .state {
    flex-shrink: 0;
    white-space: nowrap;
  }
  .state::before {
    content: "● ";
  }
  .state.saved {
    color: var(--mint);
  }
  .state.failed,
  .state.conflict {
    color: var(--red);
  }
  .bar .btn.small {
    height: 26px;
    padding: 0 10px;
    font-size: 12px;
    flex-shrink: 0;
  }
  .tools {
    display: flex;
    gap: 1px;
    margin-left: 6px;
    flex-shrink: 0;
  }
  .tools button {
    width: 28px;
    height: 26px;
    display: grid;
    place-items: center;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--text-2);
    font: 600 12.5px var(--ui-font);
    cursor: pointer;
  }
  .tools button.mono {
    font: 600 10.5px var(--mono);
  }
  .tools button:hover {
    background: var(--raised);
    color: var(--text);
  }
  .seg {
    display: flex;
    margin-left: auto;
    padding: 2px;
    border: 1px solid var(--line);
    border-radius: 8px;
    flex-shrink: 0;
  }
  .seg button {
    border: 0;
    background: none;
    color: var(--muted);
    font: 12px var(--ui-font);
    padding: 3px 10px;
    border-radius: 6px;
    cursor: pointer;
  }
  .seg button[aria-selected="true"] {
    background: var(--raised);
    color: var(--text);
  }
  kbd {
    flex-shrink: 0;
    font-size: 10.5px;
    border: 1px solid var(--line-2);
    border-radius: 5px;
    padding: 1px 5px;
  }
  @container (max-width: 560px) {
    kbd,
    .file {
      display: none;
    }
  }
  .scroll {
    overflow: auto;
    min-height: 0;
  }
  /* The text and its coloured copy lie on top of each other: the same font, the same wrap. */
  .stack {
    display: grid;
    max-width: 820px;
    margin: 0 auto;
    min-height: 100%;
  }
  .stack > * {
    grid-area: 1 / 1;
    margin: 0;
    padding: 22px 28px 40vh;
    font-size: 13.5px;
    line-height: 1.75;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
    tab-size: 2;
    font-variant-ligatures: none;
    border: 0;
  }
  .marks {
    color: var(--text-2);
    pointer-events: none;
  }
  /* Colour only: a bolder weight could be wider than the caret's text and drift from it. */
  .marks :global(.h) {
    color: var(--text);
  }
  .marks :global(.m),
  .marks :global(.q) {
    color: var(--muted);
  }
  .marks :global(.k) {
    color: var(--mint);
  }
  .marks :global(.c) {
    color: var(--amber);
  }
  .marks :global(.b) {
    color: var(--text);
  }
  textarea {
    background: transparent;
    color: transparent;
    caret-color: var(--mint);
    resize: none;
    outline: none;
    overflow: hidden;
  }
  textarea::placeholder {
    color: var(--muted);
  }
  textarea::selection {
    background: #7dd3a838;
    color: transparent;
  }
  .md {
    max-width: 820px;
    margin: 0 auto;
    padding: 24px 28px 30vh;
    color: var(--text-2);
    font-size: 14.5px;
    line-height: 1.65;
    overflow-wrap: anywhere;
  }
  .md :global(h1),
  .md :global(h2),
  .md :global(h3),
  .md :global(h4) {
    color: var(--text);
    line-height: 1.3;
    margin: 22px 0 8px;
  }
  .md :global(h1) {
    font-size: 24px;
    margin-top: 0;
  }
  .md :global(h2) {
    font-size: 18px;
  }
  .md :global(h3) {
    font-size: 15.5px;
  }
  .md :global(p) {
    margin: 8px 0;
  }
  .md :global(code) {
    font: 12.5px var(--mono);
    background: var(--raised);
    border: 1px solid var(--line);
    border-radius: 5px;
    padding: 1px 5px;
    color: var(--amber);
  }
  .md :global(pre) {
    background: var(--panel);
    border: 1px solid var(--line);
    border-radius: 10px;
    padding: 12px 14px;
    overflow-x: auto;
  }
  .md :global(pre code) {
    border: 0;
    padding: 0;
    background: none;
    color: var(--text-2);
  }
  .md :global(ul),
  .md :global(ol) {
    padding-left: 22px;
    margin: 6px 0;
  }
  .md :global(li) {
    margin: 3px 0;
  }
  .md :global(li.task) {
    list-style: none;
    margin-left: -22px;
    display: flex;
    gap: 9px;
    align-items: baseline;
  }
  .md :global(li.task input) {
    accent-color: var(--mint);
    width: 14px;
    height: 14px;
    flex-shrink: 0;
    transform: translateY(2px);
    cursor: pointer;
  }
  .md :global(li.task:has(input:checked) > span) {
    color: var(--muted);
    text-decoration: line-through;
  }
  .md :global(blockquote) {
    margin: 12px 0;
    padding: 4px 14px;
    border-left: 1px solid var(--line-2);
    color: var(--muted);
  }
  .md :global(a) {
    color: var(--blue-text);
  }
  .md :global(hr) {
    border: 0;
    border-top: 1px solid var(--line);
    margin: 18px 0;
  }
  .empty {
    color: var(--muted);
  }
</style>
