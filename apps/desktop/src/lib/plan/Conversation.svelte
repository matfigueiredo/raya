<script lang="ts">
  // What the user and the agent said on the plan's screen, in order. The agent writes Markdown.
  import { api, type Said } from "../api";
  import { t } from "../i18n.svelte";
  import { renderMarkdown } from "../markdown";

  interface Props {
    talk: Said[];
  }
  let { talk }: Props = $props();

  function follow(e: MouseEvent) {
    const a = (e.target as HTMLElement).closest("a");
    if (!a) return;
    e.preventDefault();
    if (a.dataset.url) api.openUrl(a.dataset.url);
  }
</script>

<div class="talk">
  {#each talk as s, i (i)}
    {#if s.user}
      <p class="mine" aria-label={t("plan.you")}>{s.text}</p>
    {:else}
      <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
      <div class="answer" onclick={follow}>{@html renderMarkdown(s.text)}</div>
    {/if}
  {/each}
</div>

<style>
  .talk {
    display: flex;
    flex-direction: column;
    gap: 18px;
    min-width: 0;
  }
  .talk .mine {
    align-self: flex-start;
    max-width: 100%;
    box-sizing: border-box;
    padding: 9px 13px;
    border-radius: 10px;
    background: var(--raised);
    white-space: pre-wrap;
  }
  .answer {
    line-height: 1.6;
    overflow-wrap: anywhere;
  }
  .answer > :global(:first-child) {
    margin-top: 0;
  }
  .answer > :global(:last-child) {
    margin-bottom: 0;
  }
  .answer :global(:is(h1, h2, h3, h4, h5, h6)) {
    margin: 18px 0 6px;
    font-size: 14px;
    font-weight: 600;
    letter-spacing: 0;
  }
  .answer :global(p) {
    margin: 10px 0;
    line-height: 1.6;
  }
  .answer :global(ul),
  .answer :global(ol) {
    margin: 8px 0;
    padding-left: 20px;
  }
  .answer :global(li) {
    margin: 5px 0;
  }
  .answer :global(li.task) {
    list-style: none;
    margin-left: -20px;
  }
  .answer :global(li.task input) {
    margin: 0 8px 0 0;
    pointer-events: none;
  }
  .answer :global(code) {
    padding: 1px 5px;
    border-radius: 5px;
    background: var(--raised);
    font: 12.5px var(--mono);
  }
  .answer :global(pre) {
    margin: 10px 0;
    padding: 12px 14px;
    border-radius: 10px;
    background: var(--raised);
    overflow-x: auto;
  }
  .answer :global(pre code) {
    padding: 0;
    background: none;
  }
  .answer :global(blockquote) {
    margin: 10px 0;
    color: var(--text-2);
  }
  .answer :global(a) {
    color: var(--blue-text);
  }
  .answer :global(hr) {
    margin: 16px 0;
    border: 0;
    border-top: 1px solid var(--line);
  }
</style>
