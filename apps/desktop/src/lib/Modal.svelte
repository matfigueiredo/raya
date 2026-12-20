<script lang="ts">
  import type { Snippet } from "svelte";
  import { fade, scale } from "svelte/transition";
  import { cubicOut } from "svelte/easing";
  import { t } from "./i18n.svelte";

  interface Props {
    title: string;
    width?: number;
    onClose: () => void;
    children: Snippet;
  }
  let { title, width = 620, onClose, children }: Props = $props();

  const reduce = matchMedia("(prefers-reduced-motion: reduce)").matches;

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") onClose();
  }
</script>

<svelte:window onkeydown={onKey} />

<div
  class="backdrop"
  role="presentation"
  transition:fade={{ duration: reduce ? 0 : 140 }}
  onmousedown={(e) => e.target === e.currentTarget && onClose()}
>
  <div
    class="dialog"
    role="dialog"
    aria-modal="true"
    aria-label={title}
    style="width: {width}px"
    transition:scale={{ start: 0.96, duration: reduce ? 0 : 180, easing: cubicOut }}
  >
    <header>
      <h1>{title}</h1>
      <button class="icon-btn" aria-label={t("common.close")} onclick={onClose}>
        <svg width="12" height="12" viewBox="0 0 10 10" aria-hidden="true"><path d="M0 0l10 10M10 0L0 10" stroke="currentColor" /></svg>
      </button>
    </header>
    {@render children()}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(5, 6, 8, 0.62);
    backdrop-filter: blur(3px);
  }
  .dialog {
    max-width: calc(100vw - 48px);
    max-height: calc(100vh - 48px);
    display: flex;
    flex-direction: column;
    gap: 18px;
    padding: 24px 26px 24px;
    border: 1px solid var(--line-2);
    border-radius: 16px;
    background: var(--panel-2);
    box-shadow:
      0 0 0 1px rgba(255, 255, 255, 0.02) inset,
      0 30px 80px rgba(0, 0, 0, 0.6);
    overflow: auto;
  }
  /* A short window scrolls the dialog; its parts keep their full height instead of shrinking
     and clipping what is inside them. */
  .dialog > :global(*) {
    flex-shrink: 0;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  h1 {
    margin: 0;
    font-size: 17px;
    font-weight: 650;
    letter-spacing: -0.01em;
  }
</style>
