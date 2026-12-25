<script lang="ts">
  // Which other agents a task's agent may send requests to (with the `raya` command).
  import Modal from "./Modal.svelte";
  import type { LinkView, Task } from "./api";
  import { t, taskName } from "./i18n.svelte";

  interface Props {
    task: Task;
    /** The tasks it can be linked to: started, with an agent. */
    others: Task[];
    links: LinkView[];
    paused: boolean;
    onToggle: (to: Task) => Promise<void>;
    onPause: () => void;
    onClose: () => void;
  }
  let { task, others, links, paused, onToggle, onPause, onClose }: Props = $props();
  const linked = (id: string) => links.some((l) => l.from === task.id && l.to === id);
  let busy = $state(false);
  async function toggle(to: Task) {
    if (busy) return;
    busy = true;
    await onToggle(to);
    busy = false;
  }
</script>

<Modal title={t("link.menu")} width={580} {onClose}>
  <p>{t("link.who", { a: taskName(task) })}</p>
  <ul>
    {#each others as o (o.id)}
      <li><label><input type="checkbox" checked={linked(o.id)} disabled={busy} onchange={() => toggle(o)} /><span>{taskName(o)}</span></label></li>
    {:else}
      <li class="none">{t("link.none")}</li>
    {/each}
  </ul>
  <div class="actions">
    {#if links.length}<button type="button" class="btn ghost" title={t("link.pauseHint")} onclick={onPause}>{paused ? t("link.resume") : t("link.pause")}</button>{/if}
    <button type="button" class="btn" onclick={onClose}>{t("common.close")}</button>
  </div>
</Modal>

<style>
  p {
    margin: 0 0 8px;
    color: var(--text-2);
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    max-height: 50vh;
    overflow-y: auto;
  }
  li + li {
    border-top: 1px solid var(--line);
  }
  label {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 4px;
    cursor: pointer;
  }
  label:hover {
    background: var(--raised);
  }
  .none {
    padding: 10px 4px;
    color: var(--muted);
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 16px;
  }
</style>
