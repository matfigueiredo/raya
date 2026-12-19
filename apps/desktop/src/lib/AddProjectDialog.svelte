<script lang="ts">
  import { open } from "@tauri-apps/plugin-dialog";
  import Modal from "./Modal.svelte";
  import { api, errorText, type Project } from "./api";

  interface Props {
    distros: string[];
    onClose: () => void;
    onAdded: (p: Project) => void;
  }
  let { distros, onClose, onAdded }: Props = $props();

  let path = $state("");
  let distro = $state("");
  let busy = $state(false);
  let error = $state("");
  let isLinuxPath = $derived(path.trim().startsWith("/") || path.trim().startsWith("~"));

  $effect(() => {
    if (!distro && distros.length) distro = distros[0];
  });

  async function pick() {
    const chosen = await open({ directory: true, title: "Escolha a pasta do repositório" });
    if (typeof chosen === "string") path = chosen;
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!path.trim() || busy) return;
    busy = true;
    error = "";
    try {
      onAdded(await api.addProject(path, isLinuxPath ? distro : null));
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }
</script>

<Modal title="Adicionar projeto" width={560} {onClose}>
  <form onsubmit={submit}>
    <div>
      <label class="label" for="path">Pasta do repositório git</label>
      <div class="row">
        <input id="path" class="field mono" bind:value={path} placeholder="~/projetos/meu-app  ou  C:\code\meu-app" />
        <button type="button" class="btn" onclick={pick}>Escolher…</button>
      </div>
      <p class="hint">
        Projeto no WSL: digite o caminho do Linux (começando com <span class="mono">~</span> ou
        <span class="mono">/</span>) ou escolha a pasta em <span class="mono">Linux › {distros[0] ?? "Ubuntu"}</span> no
        seletor. O agente vai rodar dentro do Linux.
      </p>
    </div>

    {#if isLinuxPath && distros.length > 1}
      <div>
        <label class="label" for="distro">Distro do WSL</label>
        <select id="distro" class="field" bind:value={distro}>
          {#each distros as d (d)}<option value={d}>{d}</option>{/each}
        </select>
      </div>
    {/if}

    {#if error}<p class="error" role="alert">{error}</p>{/if}

    <div class="actions">
      <button type="button" class="btn ghost" onclick={onClose}>Cancelar</button>
      <button type="submit" class="btn primary" disabled={!path.trim() || busy}>{busy ? "Conferindo…" : "Adicionar"}</button>
    </div>
  </form>
</Modal>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .row {
    display: flex;
    gap: 8px;
  }
  .row .btn {
    height: 38px;
    flex-shrink: 0;
  }
  .hint {
    margin: 6px 0 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--muted);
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
