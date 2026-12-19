<script lang="ts">
  import type { Snippet } from "svelte";

  interface Props {
    title: string;
    width?: number;
    onClose: () => void;
    children: Snippet;
  }
  let { title, width = 620, onClose, children }: Props = $props();

  function onKey(e: KeyboardEvent) {
    if (e.key === "Escape") onClose();
  }
</script>

<svelte:window onkeydown={onKey} />

<div class="backdrop" role="presentation" onmousedown={(e) => e.target === e.currentTarget && onClose()}>
  <div class="dialog" role="dialog" aria-modal="true" aria-label={title} style="width: {width}px">
    <header>
      <h1>{title}</h1>
      <button class="icon-btn" aria-label="Fechar" onclick={onClose}>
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
    background: rgba(5, 6, 8, 0.7);
  }
  .dialog {
    max-width: calc(100vw - 48px);
    max-height: calc(100vh - 48px);
    display: flex;
    flex-direction: column;
    gap: 16px;
    padding: 22px 24px 24px;
    border: 1px solid var(--line-2);
    border-radius: 14px;
    background: var(--panel-2);
    box-shadow: 0 24px 64px rgba(0, 0, 0, 0.6);
    overflow: auto;
  }
  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }
  h1 {
    margin: 0;
    font-size: 17px;
    font-weight: 600;
  }
</style>
