<script lang="ts">
  import Modal from "./Modal.svelte";

  interface Props {
    title: string;
    diff: string;
    onClose: () => void;
  }
  let { title, diff, onClose }: Props = $props();

  let lines = $derived(
    diff.split("\n").map((text) => {
      let kind = "";
      if (text.startsWith("diff --git") || text.startsWith("index ")) kind = "meta";
      else if (text.startsWith("+++") || text.startsWith("---")) kind = "file";
      else if (text.startsWith("@@")) kind = "hunk";
      else if (text.startsWith("+")) kind = "add";
      else if (text.startsWith("-")) kind = "del";
      return { text, kind };
    }),
  );
</script>

<Modal {title} width={1000} {onClose}>
  {#if !diff.trim()}
    <p class="empty">Nenhuma mudança em arquivos já rastreados. Arquivos novos aparecem na lista do painel.</p>
  {:else}
    <pre class="diff">{#each lines as l, i (i)}<span class={l.kind}>{l.text}
</span>{/each}</pre>
  {/if}
</Modal>

<style>
  .diff {
    margin: 0;
    max-height: 70vh;
    overflow: auto;
    padding: 14px 16px;
    border-radius: 10px;
    background: var(--term);
    font-family: var(--mono);
    font-size: 12px;
    line-height: 1.55;
    color: var(--text-2);
    user-select: text;
  }
  .meta {
    color: #5b6472;
  }
  .file {
    color: var(--text);
    font-weight: 600;
  }
  .hunk {
    color: var(--blue-text);
  }
  .add {
    color: var(--mint);
    background: #12241b;
  }
  .del {
    color: var(--red);
    background: #2a1716;
  }
  .empty {
    margin: 0;
    color: var(--muted);
  }
</style>
