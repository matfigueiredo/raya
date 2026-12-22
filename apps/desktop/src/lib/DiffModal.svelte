<script lang="ts">
  import Modal from "./Modal.svelte";
  import { t } from "./i18n.svelte";

  interface Props {
    title: string;
    diff: string;
    /** Opens at this file's part of the diff. */
    file?: { path: string; repo?: string | null };
    onClose: () => void;
  }
  let { title, diff, file, onClose }: Props = $props();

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

  let first = $derived(file ? lines.findIndex((l) => l.text.startsWith("diff --git") && l.text.endsWith(` b/${file.repo ? `${file.repo}/` : ""}${file.path}`)) : -1);
  function toFile(pre: HTMLElement) {
    const line = first > 0 ? (pre.children[first] as HTMLElement | undefined) : undefined;
    if (line) pre.scrollTop += line.getBoundingClientRect().top - pre.getBoundingClientRect().top - 14;
  }
</script>

<Modal {title} width={1000} {onClose}>
  {#if !diff.trim()}
    <p class="empty">{t("diff.empty")}</p>
  {:else}
    <pre class="diff" {@attach toFile}>{#each lines as l, i (i)}<span class={l.kind}>{l.text}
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
