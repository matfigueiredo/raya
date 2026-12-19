<script lang="ts" module>
  export interface PaletteItem {
    id: string;
    group: string;
    label: string;
    /** Second line, also searched. */
    hint?: string;
    /** Keyboard shortcut shown on the right. */
    kbd?: string;
    /** Small colored dot (task status). */
    dot?: string;
    run: () => void;
  }
</script>

<script lang="ts">
  import { onMount, tick } from "svelte";
  import { fade, fly } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { t } from "./i18n.svelte";

  interface Props {
    items: PaletteItem[];
    onClose: () => void;
  }
  let { items, onClose }: Props = $props();

  const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;
  let query = $state("");
  let active = $state(0);
  let input: HTMLInputElement;
  let list: HTMLDivElement;

  const norm = (s: string) =>
    s.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();

  let results = $derived.by(() => {
    const words = norm(query).split(/\s+/).filter(Boolean);
    if (!words.length) return items;
    const scored: { item: PaletteItem; score: number }[] = [];
    for (const item of items) {
      const label = norm(item.label);
      const hay = `${label} ${norm(item.hint ?? "")} ${norm(item.group)}`;
      if (!words.every((w) => hay.includes(w))) continue;
      const score = label.startsWith(words[0]) ? 0 : label.includes(words[0]) ? 1 : 2;
      scored.push({ item, score });
    }
    return scored.sort((a, b) => a.score - b.score).map((s) => s.item);
  });

  $effect(() => {
    query;
    active = 0;
  });

  function run(item: PaletteItem | undefined) {
    if (!item) return;
    onClose();
    item.run();
  }

  async function move(delta: number) {
    if (!results.length) return;
    active = (active + delta + results.length) % results.length;
    await tick();
    list?.querySelector<HTMLElement>(`[data-i="${active}"]`)?.scrollIntoView({ block: "nearest" });
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "ArrowDown") move(1);
    else if (e.key === "ArrowUp") move(-1);
    else if (e.key === "Enter") run(results[active]);
    else if (e.key === "Escape") onClose();
    else return;
    e.preventDefault();
  }

  onMount(() => input?.focus());
</script>

<div
  class="backdrop"
  role="presentation"
  transition:fade={{ duration: reduce ? 0 : 120 }}
  onmousedown={(e) => e.target === e.currentTarget && onClose()}
>
  <div
    class="palette"
    role="dialog"
    aria-modal="true"
    aria-label={t("pal.title")}
    transition:fly={{ y: -8, duration: reduce ? 0 : 160, easing: cubicOut }}
  >
    <div class="search">
      <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" aria-hidden="true"><circle cx="11" cy="11" r="7" /><path d="M21 21l-4-4" /></svg>
      <input
        bind:this={input}
        bind:value={query}
        onkeydown={onKey}
        placeholder={t("pal.placeholder")}
        spellcheck="false"
        autocomplete="off"
        role="combobox"
        aria-expanded="true"
        aria-controls="pal-list"
        aria-activedescendant={results[active] ? `pal-${active}` : undefined}
      />
      <kbd>Esc</kbd>
    </div>
    <div class="list" id="pal-list" role="listbox" bind:this={list}>
      {#each results as item, i (item.id)}
        {#if i === 0 || results[i - 1].group !== item.group}
          <div class="group" role="presentation">{item.group}</div>
        {/if}
        <button
          id="pal-{i}"
          data-i={i}
          class="row"
          class:on={i === active}
          role="option"
          aria-selected={i === active}
          onmousemove={() => (active = i)}
          onclick={() => run(item)}
          tabindex="-1"
        >
          {#if item.dot}<span class="dot {item.dot}"></span>{/if}
          <span class="text">
            <span class="label">{item.label}</span>
            {#if item.hint}<span class="hint">{item.hint}</span>{/if}
          </span>
          {#if item.kbd}<span class="keys">{#each item.kbd.split("+") as k}<kbd>{k}</kbd>{/each}</span>{/if}
        </button>
      {:else}
        <p class="empty">{t("pal.empty")}</p>
      {/each}
    </div>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: flex;
    justify-content: center;
    align-items: flex-start;
    padding-top: 14vh;
    background: rgba(5, 6, 8, 0.5);
    backdrop-filter: blur(2px);
  }
  .palette {
    width: 600px;
    max-width: calc(100vw - 48px);
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line-2);
    border-radius: 14px;
    background: var(--panel-2);
    box-shadow:
      0 0 0 1px rgba(255, 255, 255, 0.02) inset,
      0 30px 80px rgba(0, 0, 0, 0.6);
    overflow: hidden;
  }
  .search {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 14px 16px;
    border-bottom: 1px solid var(--line);
    color: var(--muted);
  }
  .search input {
    flex: 1;
    min-width: 0;
    border: 0;
    outline: 0;
    background: transparent;
    color: var(--text);
    font: inherit;
    font-size: 15px;
  }
  .search input::placeholder {
    color: var(--muted);
  }
  .list {
    max-height: min(420px, 56vh);
    overflow-y: auto;
    padding: 6px;
  }
  .group {
    padding: 10px 10px 4px;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .row {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 8px 10px;
    border: 0;
    border-radius: 8px;
    background: transparent;
    color: var(--text);
    text-align: left;
    cursor: pointer;
  }
  .row.on {
    background: var(--raised);
  }
  .text {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 1px;
  }
  .label,
  .hint {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .hint {
    font-size: 12px;
    color: var(--muted);
  }
  .keys {
    display: inline-flex;
    gap: 3px;
  }
  kbd {
    min-width: 20px;
    padding: 2px 6px;
    border: 1px solid var(--line-2);
    border-bottom-width: 2px;
    border-radius: 5px;
    background: var(--panel);
    color: var(--muted);
    font: 500 11px/1.3 var(--mono, monospace);
    text-align: center;
  }
  .empty {
    margin: 0;
    padding: 18px 12px;
    color: var(--muted);
  }
</style>
