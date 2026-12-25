<script lang="ts" module>
  // One width for the right column of every plan screen, kept between runs.
  const KEY = "raya.planSideW";
  const WIDTH = 360;
  const MIN = 280;
  const MAX = 720;
  const saved = Number(localStorage.getItem(KEY));
  /** What the user chose; 0: the normal width, which follows the window. */
  let width = $state(saved >= MIN && saved <= MAX ? saved : 0);
  function save(w: number) {
    width = w;
    try {
      if (w) localStorage.setItem(KEY, String(w));
      else localStorage.removeItem(KEY);
    } catch {}
  }
</script>

<script lang="ts">
  // The right column of the plan screens: dragged at its left edge, and closed when the user
  // wants the room.
  import type { Snippet } from "svelte";
  import { t } from "../i18n.svelte";
  import { tip } from "../tip";

  interface Props {
    label: string;
    closed?: boolean;
    children: Snippet;
  }
  let { label, closed = false, children }: Props = $props();

  let resizing = $state(false);
  let aside: HTMLElement;
  let shown = $state(WIDTH);
  /** The main side keeps room to be read. */
  const clamp = (w: number) => Math.round(Math.max(MIN, Math.min(MAX, (aside.parentElement?.clientWidth ?? MAX * 2) - 360, w)));

  function drag(e: PointerEvent) {
    if (e.button !== 0) return;
    e.preventDefault();
    const right = aside.getBoundingClientRect().right;
    const grip = e.currentTarget as HTMLElement;
    grip.setPointerCapture(e.pointerId);
    resizing = true;
    grip.onpointermove = (ev) => (width = clamp(right - ev.clientX));
    grip.onlostpointercapture = () => {
      resizing = false;
      grip.onpointermove = grip.onlostpointercapture = null;
      save(width);
    };
  }
  function key(e: KeyboardEvent) {
    const step = e.key === "ArrowLeft" ? 16 : e.key === "ArrowRight" ? -16 : 0;
    if (!step) return;
    e.preventDefault();
    save(clamp(aside.offsetWidth + step));
  }
</script>

{#if !closed}
  <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
  <div
    class="grip"
    class:resizing
    role="separator"
    tabindex="0"
    aria-orientation="vertical"
    aria-label={t("plan.sideWidth")}
    aria-valuenow={shown}
    aria-valuemin={MIN}
    aria-valuemax={MAX}
    use:tip={t("side.resizeTip")}
    onpointerdown={drag}
    ondblclick={() => save(0)}
    onkeydown={key}
  ></div>
{/if}
<!-- Kept while closed: what is half written in there stays. -->
<aside class="side" class:closed aria-label={label} inert={closed} style:width={width ? `${width}px` : null} bind:this={aside} bind:offsetWidth={shown}>
  {@render children()}
</aside>

<style>
  .closed {
    display: none;
  }
  .grip {
    position: relative;
    width: 0;
    flex-shrink: 0;
    z-index: 6;
    cursor: col-resize;
    touch-action: none;
  }
  .grip::before {
    content: "";
    position: absolute;
    inset: 0 auto 0 -4px;
    width: 9px;
  }
  .grip::after {
    content: "";
    position: absolute;
    inset: 0 auto 0 0;
    width: 1px;
    transition: background-color 140ms var(--ease);
  }
  .grip:hover::after {
    background: var(--line-2);
    transition-delay: 250ms;
  }
  .grip:focus-visible::after,
  .grip.resizing::after {
    background: var(--mint);
    transition-delay: 0s;
  }
  .grip:focus-visible {
    outline: none;
  }
</style>
