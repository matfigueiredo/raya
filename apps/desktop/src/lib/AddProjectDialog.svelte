<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import Modal from "./Modal.svelte";
  import { api, errorText, type Project } from "./api";
  import { t } from "./i18n.svelte";
  import { isWindows } from "./platform.svelte";

  interface Props {
    distros: string[];
    onClose: () => void;
    /** `closed`: the dialog was closed before the answer came. */
    onAdded: (p: Project, closed: boolean) => void;
  }
  let { distros, onClose, onAdded }: Props = $props();

  let path = $state("");
  let distro = $state("");
  let busy = $state(false);
  let error = $state("");
  let notGit = $state(false);
  let isLinuxPath = $derived(path.trim().startsWith("/") || path.trim().startsWith("~"));

  $effect(() => {
    if (!distro && distros.length) distro = distros[0];
  });

  async function pick() {
    const chosen = await open({ directory: true, title: t("add.pickTitle") });
    if (typeof chosen === "string") {
      path = chosen;
      notGit = false;
      error = "";
    }
  }

  async function add(mode: "init" | "plain" | null) {
    if (!path.trim() || busy) return;
    busy = true;
    error = "";
    try {
      // Closed while the folder was being checked: the project is in the list all the same
      // (it was added), but nothing opens on top of what the person moved on to.
      onAdded(await api.addProject(path, isLinuxPath && isWindows() ? distro : null, mode), closed);
    } catch (err) {
      const msg = errorText(err);
      if (msg === "NOT_GIT") notGit = true;
      else error = msg;
    } finally {
      busy = false;
    }
  }

  function submit(e: SubmitEvent) {
    e.preventDefault();
    add(null);
  }

  let closed = false;
  function close() {
    closed = true;
    onClose();
  }
</script>

<Modal title={t("add.title")} width={580} onClose={close}>
  <form onsubmit={submit}>
    <div>
      <label class="label" for="path">{t("add.folder")}</label>
      <div class="row">
        <input
          id="path"
          class="field mono"
          bind:value={path}
          oninput={() => (notGit = false)}
          placeholder={isWindows() ? "~/projetos/meu-app  ·  C:\\code\\meu-app" : "~/projetos/meu-app"}
        />
        <button type="button" class="btn" onclick={pick}>{t("add.pick")}</button>
      </div>
      <p class="hint">{isWindows() ? t("add.hint", { distro: distros[0] ?? "Ubuntu" }) : t("add.hintLocal")}</p>
    </div>

    {#if isWindows() && isLinuxPath && distros.length > 1}
      <div>
        <label class="label" for="distro">{t("add.distro")}</label>
        <select id="distro" class="field" bind:value={distro}>
          {#each distros as d (d)}<option value={d}>{d}</option>{/each}
        </select>
      </div>
    {/if}

    {#if notGit}
      <div class="notgit" role="alert">
        <h2>{t("add.notGit.title")}</h2>
        <p>{t("add.notGit.p")}</p>
        <div class="choices">
          <button type="button" class="choice rec" disabled={busy} onclick={() => add("init")}>
            <strong>{t("add.notGit.init")}</strong>
            <span>{t("add.notGit.initHint")}</span>
          </button>
          <button type="button" class="choice" disabled={busy} onclick={() => add("plain")}>
            <strong>{t("add.notGit.plain")}</strong>
            <span>{t("add.notGit.plainHint")}</span>
          </button>
        </div>
      </div>
    {/if}

    {#if error}<p class="error" role="alert">{error}</p>{/if}

    <div class="actions">
      <button type="button" class="btn ghost" onclick={close}>{t("common.cancel")}</button>
      {#if !notGit}
        <button type="submit" class="btn primary" disabled={!path.trim() || busy}>{busy ? t("add.checking") : t("add.add")}</button>
      {/if}
    </div>
  </form>
</Modal>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 18px;
  }
  .row {
    display: flex;
    gap: 8px;
  }
  .row .btn {
    height: 40px;
    flex-shrink: 0;
  }
  .hint {
    margin: 8px 0 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--muted);
  }
  .notgit {
    padding: 16px;
    border: 1px solid #3a3222;
    border-radius: 12px;
    background: #1b1810;
  }
  .notgit h2 {
    margin: 0 0 6px;
    font-size: 14px;
    font-weight: 600;
    color: var(--amber);
  }
  .notgit p {
    margin: 0 0 14px;
    font-size: 12.5px;
    line-height: 1.55;
    color: var(--text-2);
  }
  .choices {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 8px;
  }
  .choice {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px;
    border: 1px solid var(--line-2);
    border-radius: 10px;
    background: var(--raised);
    text-align: left;
  }
  .choice:hover:not(:disabled) {
    border-color: #4a5260;
  }
  .choice.rec {
    border-color: #3a5a48;
    background: var(--mint-bg);
  }
  .choice strong {
    font-size: 13px;
  }
  .choice span {
    font-size: 11.5px;
    color: var(--muted);
    line-height: 1.4;
  }
  .error {
    margin: 0;
    padding: 10px 12px;
    border-radius: 8px;
    background: #2a1716;
    color: var(--red);
    user-select: text;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
  .actions .btn {
    height: 38px;
  }
</style>
