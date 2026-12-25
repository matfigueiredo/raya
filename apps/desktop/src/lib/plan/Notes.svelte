<script lang="ts" module>
  /** Pasted images, to show them small while Raya is open. The agent gets the file. */
  const seen = new Map<string, string>();
</script>

<script lang="ts">
  // The user's notes in a plan: words, links, files and screenshots. One field for both kinds: a
  // note sent goes to who is working now and to who starts later; the others are only the user's.
  import { onMount } from "svelte";
  import { api, type Note } from "../api";
  import { t } from "../i18n.svelte";
  import { tip } from "../tip";
  import type { PlanDraft } from "./drafts.svelte";
  import Talk, { type TalkState } from "./Talk.svelte";

  interface Props {
    notes: Note[];
    draft: PlanDraft;
    busy: boolean;
    talk: TalkState;
    onTalk: (button: HTMLElement) => void;
    onAdd: (text: string, files: string[], send: boolean) => Promise<boolean>;
    onSend: (id: string) => void;
    onRemove: (id: string) => void;
    onPick: () => Promise<string[]>;
    /** Saves a pasted image where the agent can read it; "" when it could not. */
    onImage: (bytes: Uint8Array, ext: string) => Promise<string>;
  }
  let { notes, draft: d, busy, talk, onTalk, onAdd, onSend, onRemove, onPick, onImage }: Props = $props();

  const nameOf = (path: string) => path.split(/[\\/]/).pop() || path;
  /** The text in pieces, its links apart. */
  const pieces = (text: string) => text.split(/(https?:\/\/[^\s<>"]+)/g).map((s, i) => ({ s, link: i % 2 === 1 }));

  function keep(paths: string[]) {
    d.files = [...new Set([...d.files, ...paths.filter(Boolean)])];
  }
  const empty = $derived(!d.note.trim() && !d.files.length);
  async function add(send: boolean) {
    if (empty) return;
    if (await onAdd(d.note.trim(), [...d.files], send)) {
      d.note = "";
      d.files = [];
    }
  }
  async function paste(e: ClipboardEvent) {
    const file = [...(e.clipboardData?.files ?? [])].find((f) => f.type.startsWith("image/"));
    if (!file) return;
    e.preventDefault();
    const path = await onImage(new Uint8Array(await file.arrayBuffer()), file.type.split("/")[1]);
    if (!path) return;
    seen.set(path, URL.createObjectURL(file));
    keep([path]);
  }
  let form: HTMLFormElement;
  onMount(() => {
    const got = (e: Event) => keep((e as CustomEvent<string[]>).detail);
    form.addEventListener("raya:files", got);
    return () => form.removeEventListener("raya:files", got);
  });
</script>

{#snippet file(path: string)}
  {#if seen.has(path)}<img src={seen.get(path)} alt="" />{:else}
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linejoin="round" aria-hidden="true"><path d="M6 3h8l4 4v14H6zM14 3v4h4" /></svg>
  {/if}
  <span class="fname" title={path}>{nameOf(path)}</span>
{/snippet}

{#snippet x()}<svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><path d="M6 6l12 12M18 6L6 18" /></svg>{/snippet}

<section>
  <label for="plan-note"><h2>{t("note.title")}</h2></label>
  <form class="composer" bind:this={form} onsubmit={(e) => (e.preventDefault(), add(false))} data-drop-files>
    <textarea
      id="plan-note"
      data-say
      placeholder={t("note.placeholder")}
      bind:value={d.note}
      onpaste={paste}
      onkeydown={(e) => {
        if (e.key !== "Enter" || e.shiftKey || e.isComposing) return;
        e.preventDefault();
        form.requestSubmit();
      }}
    ></textarea>
    {#if d.files.length}
      <ul class="files">
        {#each d.files as path (path)}
          <li>{@render file(path)}<button type="button" class="x" aria-label={t("note.removeFile", { name: nameOf(path) })} onclick={() => (d.files = d.files.filter((f) => f !== path))}>{@render x()}</button></li>
        {/each}
      </ul>
    {/if}
    <div class="bar">
      <button type="button" class="btn ghost clip" aria-label={t("note.attach")} use:tip={t("note.attachTip")} onclick={async () => keep(await onPick())}>
        <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M20 11l-8.5 8.5a5 5 0 0 1-7-7L13 4a3.3 3.3 0 0 1 4.7 4.7l-8.5 8.5a1.7 1.7 0 0 1-2.4-2.4L14.5 7" /></svg>
      </button>
      <Talk {talk} {onTalk} small />
      <button type="submit" class="btn keep" disabled={busy || empty} use:tip={t("note.keepTip")}>{t("note.keep")}</button>
      <button type="button" class="btn" disabled={busy || empty} use:tip={t("note.sendTip")} onclick={() => add(true)}>{t("plan.send")}</button>
    </div>
  </form>
  {#if notes.length}
    <ul class="given">
      {#each [...notes].reverse() as n (n.id)}
        <li>
          <div class="what">
            {#if n.text}<p>{#each pieces(n.text) as p, i (i)}{#if p.link}<button type="button" class="link" onclick={() => api.openUrl(p.s)}>{p.s}</button>{:else}{p.s}{/if}{/each}</p>{/if}
            {#each n.files as path (path)}<div class="given-file">{@render file(path)}</div>{/each}
            {#if n.private}<div class="own-note">{t("note.private")}<button type="button" class="link" disabled={busy} onclick={() => onSend(n.id)}>{t("note.sendNow")}</button></div>{/if}
          </div>
          <button type="button" class="x" aria-label={t("note.remove")} use:tip={t("note.remove")} onclick={() => onRemove(n.id)}>{@render x()}</button>
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .composer {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line-2);
    border-radius: 10px;
    background: var(--raised);
  }
  .composer:focus-within {
    border-color: var(--mint);
  }
  textarea {
    box-sizing: border-box;
    width: 100%;
    /* Grows with the text, up to a point; then it scrolls. */
    field-sizing: content;
    min-height: 68px;
    max-height: 220px;
    padding: 10px 12px 4px;
    border: 0;
    outline: none;
    background: transparent;
    color: var(--text);
    font: inherit;
    line-height: 1.5;
    resize: none;
  }
  .bar {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px;
  }
  .clip {
    display: grid;
    place-items: center;
    width: 34px;
    padding: 0;
  }
  .bar :global(.btn) {
    height: 32px;
  }
  .bar .btn:not(.clip) {
    padding: 0 10px;
  }
  .keep {
    margin-left: auto;
  }
  .own-note {
    display: flex;
    gap: 10px;
    color: var(--muted);
    font-size: 12.5px;
  }
  ul {
    margin: 0;
    padding: 0;
    list-style: none;
  }
  .files {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    padding: 4px 10px;
  }
  .files li {
    display: flex;
    align-items: center;
    gap: 6px;
    max-width: 100%;
    box-sizing: border-box;
    padding: 3px 2px 3px 7px;
    border-radius: 7px;
    background: #262b33;
    font-size: 12px;
  }
  .files img {
    width: 28px;
    height: 28px;
  }
  img {
    border-radius: 5px;
    object-fit: cover;
    flex-shrink: 0;
  }
  svg {
    flex-shrink: 0;
  }
  .fname {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .given {
    margin-top: 6px;
  }
  .given li {
    display: flex;
    gap: 8px;
    padding: 10px 0;
    line-height: 1.45;
  }
  .given li + li {
    border-top: 1px solid var(--line);
  }
  .what {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 6px;
  }
  .what p {
    margin: 0;
    white-space: pre-wrap;
    overflow-wrap: anywhere;
  }
  .given-file {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    color: var(--text-2);
    font-size: 12.5px;
  }
  .given-file img {
    width: 56px;
    height: 40px;
  }
  .link {
    padding: 0;
    border: 0;
    background: none;
    color: var(--blue-text);
    font: inherit;
    text-align: left;
    overflow-wrap: anywhere;
    cursor: pointer;
  }
  .link:hover {
    text-decoration: underline;
  }
  .x {
    display: grid;
    place-items: center;
    flex-shrink: 0;
    width: 24px;
    height: 24px;
    padding: 0;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--muted);
    cursor: pointer;
  }
  .x:hover {
    background: #2a2f37;
    color: var(--text);
  }
</style>
