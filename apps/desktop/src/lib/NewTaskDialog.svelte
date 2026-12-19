<script lang="ts">
  import { tip } from "./tip";
  import Modal from "./Modal.svelte";
  import { api, agentLabel, errorText, locationLabel, type Agent, type Project, type Task } from "./api";
  import { settings } from "./settings.svelte";
  import { t } from "./i18n.svelte";

  interface Props {
    project: Project;
    onClose: () => void;
    onCreated: (task: Task) => void;
  }
  let { project, onClose, onCreated }: Props = $props();

  let prompt = $state("");
  let agent = $state<Agent>(settings.default_agent);
  let branch = $state("");
  let branchTouched = $state(false);
  let installDeps = $state(settings.install_deps);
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

  const agentIds: Agent[] = ["claude", "codex", "gemini", "opencode", "shell"];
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

  function isMissing(id: Agent) {
    return id !== "shell" && installed !== null && !installed.includes(id);
  }
  function hint(id: Agent): string {
    if (id === "shell") return t("new.hint.noAgent");
    if (installed === null) return t("new.hint.checking");
    if (!installed.includes(id)) return project.location.kind === "wsl" ? t("new.hint.missingWsl") : t("new.hint.missing");
    return t(`new.maker.${id}`);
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

<Modal title={t("new.title")} width={640} {onClose}>
  <form onsubmit={submit}>
    <div class="where">
      <span class="proj">{project.name}</span>
      <span class="chip" class:wsl={project.location.kind === "wsl"}>{locationLabel(project.location)}</span>
      {#if project.git}
        <span class="from" use:tip={t("new.fromTip", { branch: project.base_branch })}>
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="12" r="2" /><path d="M6 7v10M6 9c0 3 3 3 10 3" /></svg>
          {t("new.from")} <span class="mono">{project.base_branch}</span>
        </span>
      {/if}
    </div>

    <div class="field-group">
      <label class="label" for="prompt">{t("new.prompt")}</label>
      <!-- svelte-ignore a11y_autofocus -->
      <textarea id="prompt" aria-describedby="prompt-hint" class="field" rows="4" autofocus bind:value={prompt} onkeydown={onKey} placeholder={t("new.promptPh")}></textarea>
      <p class="hint" id="prompt-hint">{t("new.promptHint")}</p>
    </div>

    <div class="field-group">
      <span class="label">{t("new.agent")}</span>
      <div class="agents" role="radiogroup" aria-label={t("new.agent")}>
        {#each agentIds as id (id)}
          <button
            type="button"
            role="radio"
            aria-checked={agent === id}
            class="agent"
            class:on={agent === id}
            disabled={isMissing(id)}
            onclick={() => (agent = id)}
          >
            <span class="radio" aria-hidden="true"></span>
            <span class="agent-text">
              <span class="agent-name">{id === "shell" ? t("new.onlyTerminal") : agentLabel[id]}</span>
              <small>{hint(id)}</small>
            </span>
          </button>
        {/each}
      </div>
    </div>

    {#if project.git}
      <div class="field-group">
        <label class="label" for="branch">{t("new.branch")}</label>
        <input
          id="branch"
          class="field mono"
          value={shownBranch}
          oninput={(e) => {
            branchTouched = true;
            branch = (e.currentTarget as HTMLInputElement).value;
          }}
        />
        <p class="hint">{project.location.kind === "wsl" ? t("new.branchHintWsl") : t("new.branchHintWin")}</p>
      </div>
    {:else}
      <p class="hint plain">{t("new.plainHint")}</p>
    {/if}

    <label class="check">
      <input type="checkbox" bind:checked={installDeps} />
      {t("new.install")}
    </label>

    {#if error}<p class="error" role="alert">{error}</p>{/if}

    <div class="actions">
      <button type="button" class="btn ghost" onclick={onClose}>{t("common.cancel")}</button>
      <button type="submit" class="btn primary" disabled={!prompt.trim() || busy}>
        {busy ? t("new.creating") : t("new.create")}
        {#if !busy}<span class="keys"><kbd>Ctrl</kbd><kbd>Enter</kbd></span>{/if}
      </button>
    </div>
  </form>
</Modal>

<style>
  form {
    display: flex;
    flex-direction: column;
    gap: 20px;
  }
  .where {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: -6px;
    font-size: 12.5px;
    color: var(--muted);
  }
  .proj {
    color: var(--text);
    font-weight: 600;
  }
  .chip {
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--blue-bg);
    color: var(--blue-text);
    font-size: 11px;
    font-weight: 600;
  }
  .chip.wsl {
    background: var(--mint-bg);
    color: var(--mint);
  }
  .from {
    margin-left: auto;
    display: inline-flex;
    align-items: center;
    gap: 6px;
    color: var(--muted);
    font-size: 12px;
    cursor: default;
  }
  .from .mono {
    color: var(--text-2);
  }
  textarea {
    resize: vertical;
    line-height: 1.55;
    font-size: 14px;
  }
  .agents {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 8px;
  }
  .agent {
    display: flex;
    align-items: flex-start;
    gap: 8px;
    padding: 10px;
    border: 1px solid var(--line-2);
    border-radius: 10px;
    background: var(--raised);
    color: var(--text-2);
    text-align: left;
  }
  .agent:hover:not(:disabled) {
    border-color: #4a5260;
  }
  .agent:disabled {
    border-style: dashed;
    background: transparent;
    opacity: 0.55;
  }
  .radio {
    width: 14px;
    height: 14px;
    margin-top: 1px;
    flex-shrink: 0;
    border-radius: 50%;
    border: 1.5px solid #5b6472;
  }
  .agent.on {
    border-color: var(--mint);
    background: var(--mint-bg);
    color: var(--text);
  }
  .agent.on .radio {
    border: 4px solid var(--mint);
  }
  .agent-text {
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .agent-name {
    font-weight: 600;
    font-size: 12.5px;
  }
  .agent small {
    font-size: 11px;
    line-height: 1.3;
    color: var(--muted);
  }
  .hint {
    margin: 8px 0 0;
    font-size: 12px;
    line-height: 1.5;
    color: var(--muted);
  }
  .hint.plain {
    margin: 0;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--raised);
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
    padding-top: 4px;
  }
  .actions .btn {
    height: 38px;
    display: inline-flex;
    align-items: center;
    gap: 10px;
  }
  .keys {
    display: inline-flex;
    gap: 3px;
  }
  .keys kbd {
    border-color: rgba(11, 26, 18, 0.25);
    background: rgba(11, 26, 18, 0.12);
    color: var(--mint-ink);
  }
</style>
