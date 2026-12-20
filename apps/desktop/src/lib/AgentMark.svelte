<script lang="ts">
  import type { Agent } from "./api";
  import { agentMarks } from "./agentMarks";

  let { agent }: { agent: Agent } = $props();
  const mark = $derived(agentMarks[agent]);
</script>

<span class="mark" style:color={mark.tint} style:background={mark.bg} aria-hidden="true">
  <svg viewBox={mark.viewBox ?? "0 0 24 24"}>
    {#if mark.fill}
      <path fill="currentColor" fill-rule={mark.evenodd ? "evenodd" : "nonzero"} d={mark.fill} />
    {:else if mark.stroke}
      <path fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" d={mark.stroke} />
    {/if}
  </svg>
</span>

<style>
  .mark {
    display: inline-grid;
    place-items: center;
    width: 30px;
    height: 30px;
    border-radius: 8px;
    flex-shrink: 0;
  }
  svg {
    width: 17px;
    height: 17px;
  }
</style>
