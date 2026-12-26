<script lang="ts">
  // What was agreed in this project's plans, and whether it still holds on the base branch.
  import { onDestroy, untrack } from "svelte";
  import { api, type Deal, type Deals, type Project } from "../api";
  import { t } from "../i18n.svelte";
  import { byPlan, first, who } from "./deals";
  import Side from "./Side.svelte";
  import "./plan.css";

  interface Props {
    project: Project;
    deals: Deals;
    base: string;
    /** Runs a decision and takes in what it changed. `wake`: the task that gets a message. */
    onDo: (run: () => Promise<Deals>, wake?: string | null) => Promise<boolean>;
    onOpen: (taskId: string) => void;
    /** Starts a request with this text: the task that took care of it is gone. */
    onAsk: (text: string) => void;
  }
  let { project, deals, base, onDo, onOpen, onAsk }: Props = $props();

  let mine = $derived(deals.list.filter((x) => x.project_id === project.id));
  let groups = $derived(byPlan(mine));
  let old = $derived(mine.filter((x) => x.state === "retired"));
  let asks = $derived(deals.asks.filter((a) => a.project_id === project.id));
  let checking = $derived(deals.checking.includes(project.id));

  // Opens on what needs the user; from there on, only the user moves it.
  let picked = $state(untrack(() => first(deals.list.filter((x) => x.project_id === project.id))?.id ?? ""));
  let deal = $derived(mine.find((x) => x.id === picked) ?? null);

  let busy = $state(false);
  async function act(run: () => Promise<Deals>, wake?: string | null) {
    if (busy) return;
    busy = true;
    await onDo(run, wake);
    busy = false;
  }
  const send = (x: Deal) => act(() => api.dealSend(x.id), x.helper);
  async function wrong(x: Deal) {
    await act(() => api.dealJudge(x.id, false));
    if (x.helper) await send(x);
  }

  // The picture of the deal on screen, and only that one, stays in memory.
  let image = $state("");
  const free = () => image && URL.revokeObjectURL(image);
  let shown = $derived(deal?.look ? `${deal.id}|${deal.state === "look"}` : "");
  $effect(() => {
    const id = shown.split("|")[0];
    image = "";
    if (!id) return;
    let off = false;
    api
      .dealImage(id)
      .then((bytes) => {
        if (!off) image = URL.createObjectURL(new Blob([bytes]));
      })
      .catch(() => {});
    return () => {
      off = true;
      free();
    };
  });
  onDestroy(free);
</script>

{#snippet row(x: Deal)}
  <button type="button" class="row {x.state}" aria-current={picked === x.id} onclick={() => (picked = x.id)}>
    <i class="dot" aria-hidden="true"></i>
    <span class="text">{x.text}</span>
    {#if x.state !== "holds" && x.state !== "seen" && x.state !== "retired"}<span class="note">{t(`deals.is.${x.state}`)}</span>{/if}
  </button>
{/snippet}

{#snippet test(x: Deal)}
  {#if x.proof}
    <details>
      <summary>{t("deals.test")}</summary>
      <p class="muted">{x.proof.file}</p>
      <pre>{x.proof.test}</pre>
    </details>
  {/if}
{/snippet}

<!-- The way out when the agent can help, and when its task is gone. -->
{#snippet help(x: Deal, label: string)}
  <div class="acts">
    {#if x.helper}
      <button type="button" class="btn primary" disabled={busy} onclick={() => send(x)}>{label}</button>
    {:else}
      <button type="button" class="btn primary" onclick={() => onAsk(t("deals.askNew", { text: x.text }))}>{t("deals.newTask")}</button>
    {/if}
    {@render retire(x)}
  </div>
{/snippet}

{#snippet retire(x: Deal)}
  <button type="button" class="btn" disabled={busy} onclick={() => act(() => api.dealRetire(x.id, true))}>{t("deals.retire")}</button>
{/snippet}

<div class="plan-screen">
  <div class="main">
    <div class="form">
      <h1>{t("deals.title")}</h1>
      {#each asks as a (a.run)}
        <section class="part">
          <h2>{t("deals.allow")}</h2>
          <pre>{a.run}</pre>
          <div class="acts">
            <button type="button" class="btn primary" disabled={busy} onclick={() => act(() => api.testAllow(a.project_id, a.run, true))}>{t("deals.yes")}</button>
            <button type="button" class="btn" disabled={busy} onclick={() => act(() => api.testAllow(a.project_id, a.run, false))}>{t("deals.no")}</button>
          </div>
        </section>
      {/each}
      {#each groups as g (g.id)}
        <section>
          <h2>{g.title}</h2>
          {#each g.list as x (x.id)}{@render row(x)}{/each}
        </section>
      {/each}
      {#if old.length}
        <details>
          <summary>{t("deals.old", { n: old.length })}</summary>
          {#each old as x (x.id)}{@render row(x)}{/each}
        </details>
      {/if}
      <p class="muted" role="status">{checking ? t("deals.checking") : ""}</p>
    </div>
  </div>
  <Side label={t("deals.one")}>
    {#if deal}
      {@const x = deal}
      <h1>{x.text}</h1>
      {#if x.look && !x.proof}
        <div class="shot">{#if image}<img src={image} alt={x.text} />{/if}</div>
      {/if}
      {#if x.state === "broken" && !x.look}
        {@const by = who(x)}
        {#if by}
          <section>
            <h2>{t("deals.who")}</h2>
            <p>{by}</p>
          </section>
        {/if}
        <section>
          <h2>{t("deals.now", { base })}</h2>
          <pre class="bad">{x.said}</pre>
        </section>
        {@render test(x)}
        {@render help(x, t("deals.send"))}
      {:else if x.state === "broken"}
        {@render help(x, t("deals.send"))}
      {:else if x.state === "unproven"}
        <p>{t("deals.noTest")}</p>
        {@render help(x, t("deals.prove"))}
      {:else if x.state === "changed"}
        <p>{t("deals.testChanged")}</p>
        {@render test(x)}
        {@render help(x, t("deals.prove"))}
      {:else if x.state === "unsure"}
        <p>{t("deals.cannot", { base })}</p>
        {#if x.said}<pre>{x.said}</pre>{/if}
        {@render test(x)}
        <div class="acts">
          <button type="button" class="btn" disabled={busy || checking} onclick={() => act(() => api.dealAgain(x.id))}>{t("deals.again")}</button>
          {@render retire(x)}
        </div>
      {:else if x.state === "look"}
        <div class="acts">
          <button type="button" class="btn primary" disabled={busy} onclick={() => act(() => api.dealJudge(x.id, true))}>{t("deals.right")}</button>
          <button type="button" class="btn" disabled={busy} onclick={() => wrong(x)}>{t("deals.wrong")}</button>
        </div>
      {:else if x.state === "sent" || x.state === "open"}
        {#if x.state === "sent"}<p>{t("deals.withAgent")}</p>{/if}
        {@const to = x.state === "sent" ? x.sent : x.helper}
        <div class="acts">
          {#if to}<button type="button" class="btn" onclick={() => onOpen(to)}>{t("plan.openTerminal")}</button>{/if}
          {#if x.state === "sent"}{@render retire(x)}{/if}
        </div>
      {:else if x.state === "retired"}
        <div class="acts"><button type="button" class="btn" disabled={busy} onclick={() => act(() => api.dealRetire(x.id, false))}>{t("deals.back")}</button></div>
      {:else}
        {#if x.proof}
          <section>
            <h2>{t("deals.without")}</h2>
            <pre>{x.proof.red_said}</pre>
          </section>
          {@render test(x)}
        {/if}
        <div class="acts">{@render retire(x)}</div>
      {/if}
    {/if}
  </Side>
</div>

<style>
  .row {
    width: calc(100% + 24px);
    border: 0;
    background: transparent;
    color: inherit;
    font: inherit;
    text-align: left;
  }
  .row[aria-current="true"] {
    background: var(--raised);
  }
  section .row {
    margin-top: 2px;
  }
  .dot {
    width: 8px;
    height: 8px;
    box-sizing: border-box;
    flex-shrink: 0;
    border: 1.5px solid var(--muted);
    border-radius: 50%;
  }
  .holds .dot,
  .seen .dot {
    border-color: var(--mint);
    background: var(--mint);
  }
  .broken .dot {
    border-color: var(--red);
    background: var(--red);
  }
  .broken .note,
  .bad {
    color: var(--red) !important;
  }
  .look .dot {
    border-color: var(--amber);
    background: var(--amber);
  }
  .look .note {
    color: var(--amber) !important;
  }
  .retired .text {
    color: var(--muted);
  }
  pre {
    margin: 0;
    color: var(--muted);
    font: 12px/1.55 var(--mono, "JetBrains Mono", monospace);
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  summary {
    width: fit-content;
    color: var(--muted);
    cursor: pointer;
  }
  summary:hover {
    color: var(--text);
  }
  details > :global(p),
  details > pre {
    margin-top: 8px;
  }
  /* Its room is there before the picture arrives. */
  .shot {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 160px;
    border-radius: 8px;
    background: var(--bg);
    overflow: hidden;
  }
  .shot img {
    max-width: 100%;
    max-height: 420px;
  }
</style>
