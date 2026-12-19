<script lang="ts">
  import Modal from "./Modal.svelte";
  import { api, errorText, locationLabel, type Agent, type Project, type Task } from "./api";

  interface Props {
    project: Project;
    onClose: () => void;
    onCreated: (task: Task) => void;
  }
  let { project, onClose, onCreated }: Props = $props();

  let prompt = $state("");
  let agent = $state<Agent>("claude");
  let branch = $state("");
  let branchTouched = $state(false);
  let installDeps = $state(true);
  let busy = $state(false);
  let error = $state("");

  function slugify(s: string): string {
    const base = s
      .split("\n")[0]
      .slice(0, 60)
      .normalize("NFD")
      .replace(/[\u0300-\u036f]/g, "")
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "");
    const words: string[] = [];
    for (const w of base.split("-")) {
      if (words.join("-").length + w.length + 1 > 40) break;
      if (w) words.push(w);
    }
    return words.join("-") || "tarefa";
  }

  let suggested = $derived(`raya/${slugify(prompt)}`);
  let shownBranch = $derived(branchTouched ? branch : suggested);

  const agents: { id: Agent; label: string }[] = [
    { id: "claude", label: "Claude Code" },
    { id: "codex", label: "Codex" },
    { id: "gemini", label: "Gemini CLI" },
    { id: "opencode", label: "OpenCode" },
    { id: "shell", label: "Só terminal" },
  ];
  // null while checking; then the agents installed on the project's side.
  let installed = $state<Agent[] | null>(null);
  $effect(() => {
    api
      .availableAgents(project.id)
      .then((list) => {
        installed = list;
        if (agent !== "shell" && !list.includes(agent) && list.length) agent = list[0];
      })
      .catch(() => (installed = ["claude", "codex", "gemini", "opencode"]));
  });
  function hint(id: Agent): string {
    if (id === "shell") return "sem agente";
    if (installed === null) return "conferindo…";
    if (!installed.includes(id)) return project.location.kind === "wsl" ? "não instalado no WSL" : "não instalado";
    return id === "claude" ? "estado exato" : "instalado";
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (!prompt.trim() || busy) return;
    busy = true;
    error = "";
    try {
      const task = await api.createTask({
        project_id: project.id,
        prompt,
        agent,
        branch: branchTouched ? branch : null,
        install_deps: installDeps,
      });
      onCreated(task);
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && e.ctrlKey) {
      (e.currentTarget as HTMLElement).closest("form")?.requestSubmit();
    }
  }
</script>

<Modal title="Nova tarefa" {onClose}>
  <form onsubmit={submit}>
    <p class="where">
      projeto <strong>{project.name}</strong> · {locationLabel(project.location)} · a partir de
      <span class="mono">{project.base_branch}</span>
    </p>

    <div>
      <label class="label" for="prompt">O que o agente vai fazer</label>
      <!-- svelte-ignore a11y_autofocus -->
      <textarea
        id="prompt"
        class="field"
        rows="4"
        autofocus
        bind:value={prompt}
        onkeydown={onKey}
        placeholder="Ex.: adicionar pagamento via Pix no checkout e mostrar o QR Code na etapa de pagamento"
      ></textarea>
    </div>

    <div>
      <span class="label">Agente</span>
      <div class="agents" role="radiogroup" aria-label="Agente">
        {#each agents as a (a.id)}
          <button
            type="button"
            role="radio"
            aria-checked={agent === a.id}
            class="agent"
            class:on={agent === a.id}
            disabled={a.id !== "shell" && installed !== null && !installed.includes(a.id)}
            onclick={() => (agent = a.id)}
          >
            <span>{a.label}</span>
            <small>{hint(a.id)}</small>
          </button>
        {/each}
      </div>
    </div>

    <div>
      <label class="label" for="branch">Branch</label>
      <input
        id="branch"
        class="field mono"
        value={shownBranch}
        oninput={(e) => {
          branchTouched = true;
          branch = (e.currentTarget as HTMLInputElement).value;
        }}
      />
      <p class="hint">
        O worktree fica {project.location.kind === "wsl" ? "no disco do Linux (~/raya/…), longe do /mnt/c lento" : "em %USERPROFILE%\\raya\\…"}.
        O <span class="mono">.env</span> da pasta principal é copiado e a tarefa ganha uma porta só dela.
      </p>
    </div>

    <label class="check">
      <input type="checkbox" bind:checked={installDeps} />
      Instalar dependências antes de começar (se houver package.json)
    </label>

    {#if error}<p class="error" role="alert">{error}</p>{/if}

    <div class="actions">
      <button type="button" class="btn ghost" onclick={onClose}>Cancelar</button>
      <button type="submit" class="btn primary" disabled={!prompt.trim() || busy}>
        {busy ? "Criando o worktree…" : "Criar e iniciar"}
        {#if !busy}<span class="mono kbd">Ctrl Enter</span>{/if}
      </button>
    </div>
  </form>
</Modal>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 16px;
  }
  .where {
    margin: -6px 0 0;
    color: var(--muted);
    font-size: 12px;
  }
  .where strong {
    color: var(--text);
    font-weight: 500;
  }
  textarea {
    resize: vertical;
    line-height: 1.5;
  }
  .agents {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 8px;
  }
  .agent {
    height: 52px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    justify-content: center;
    padding: 0 12px;
    border: 1px solid var(--line-2);
    border-radius: 8px;
    background: var(--raised);
    color: var(--text-2);
    text-align: left;
  }
  .agent span {
    font-weight: 600;
  }
  .agent small {
    font-size: 11px;
    color: var(--muted);
  }
  .agent.on {
    border: 2px solid var(--mint);
    background: var(--mint-bg);
    color: var(--text);
  }
  .hint {
    margin: 6px 0 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--muted);
  }
  .check {
    display: flex;
    align-items: center;
    gap: 10px;
    color: var(--text-2);
  }
  .check input {
    width: 16px;
    height: 16px;
    accent-color: var(--mint);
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
  .kbd {
    margin-left: 6px;
    font-size: 11px;
    font-weight: 500;
    opacity: 0.75;
  }
</style>
