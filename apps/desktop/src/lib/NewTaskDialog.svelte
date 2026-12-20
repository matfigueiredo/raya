<script lang="ts">
  import { tip } from "./tip";
  import Modal from "./Modal.svelte";
  import { api, agentLabel, errorText, locationLabel, type Agent, type Project, type Task } from "./api";
  import { settings } from "./settings.svelte";
  import { t } from "./i18n.svelte";

  interface Props {
    project: Project;
    /** "draft": jot a task down in Backlog (no agent, no branch yet). "start": start such a draft. */
    variant?: "new" | "draft" | "start";
    draftTask?: Task | null;
    onClose: () => void;
    onCreated: (task: Task) => void;
  }
  let { project, variant = "new", draftTask = null, onClose, onCreated }: Props = $props();

  let prompt = $state(draftTask?.prompt || draftTask?.title || "");
  let agent = $state<Agent>(draftTask?.agent ?? settings.default_agent);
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
  /** "new": a new branch, named in plain sight (a suggestion follows the message until edited).
   *  "existing": work on a branch the project already has. */
  let branchMode = $state<"new" | "existing">("new");
  $effect(() => {
    if (!branchTouched) branch = suggested;
  });
  let branches = $state<string[] | null>(null);
  let existing = $state("");
  function useExisting() {
    branchMode = "existing";
    if (branches === null) {
      api
        .listBranches(project.id)
        .then((list) => {
          branches = list.filter((b) => b !== project.base_branch);
          if (!existing) existing = branches[0] ?? "";
        })
        .catch(() => (branches = []));
    }
  }
  let branchMissing = $derived(project.git && (branchMode === "new" ? !branch.trim() : !existing));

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
    if (busy || (variant !== "draft" && branchMissing)) return;
    if (variant === "draft" && !prompt.trim()) {
      error = t("new.draftNeedsText");
      return;
    }
    // No message and the suggested name untouched: Raya picks a free name (tarefa, tarefa-2...).
    const autoBranch = !prompt.trim() && !branchTouched;
    busy = true;
    error = "";
    try {
      const chosen = !project.git ? null : branchMode === "existing" ? existing : autoBranch ? null : branch.trim();
      let task: Task;
      if (variant === "draft") {
        task = await api.createDraft({ project_id: project.id, prompt, agent });
      } else if (variant === "start" && draftTask) {
        if (prompt !== draftTask.prompt || agent !== draftTask.agent) {
          // Kept on the card even if starting then fails (a branch that already exists, say).
          Object.assign(draftTask, await api.updateDraft(draftTask.id, draftTask.prompt === prompt ? draftTask.title : "", prompt, agent));
        }
        task = await api.startTask(draftTask.id, { branch: chosen, existing_branch: project.git && branchMode === "existing", install_deps: installDeps });
      } else {
        task = await api.createTask({
          project_id: project.id,
          prompt,
          agent,
          branch: chosen,
          existing_branch: project.git && branchMode === "existing",
          install_deps: installDeps,
        });
      }
      onCreated(task);
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  /** `autofocus` does nothing when the button that opened the dialog still has focus. */
  function focusNow(node: HTMLTextAreaElement) {
    node.focus();
  }

  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && e.ctrlKey) {
      (e.currentTarget as HTMLElement).closest("form")?.requestSubmit();
    }
  }
</script>

<Modal title={variant === "draft" ? t("new.draftTitle") : variant === "start" ? t("new.startTitle") : t("new.title")} width={640} {onClose}>
  <form onsubmit={submit}>
    <div class="where">
      <span class="proj">{project.name}</span>
      <span class="chip" class:wsl={project.location.kind === "wsl"}>{locationLabel(project.location)}</span>
      {#if project.git && branchMode === "new" && variant !== "draft"}
        <span class="from" use:tip={t("new.fromTip", { branch: project.base_branch })}>
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="12" r="2" /><path d="M6 7v10M6 9c0 3 3 3 10 3" /></svg>
          {t("new.from")} <span class="mono">{project.base_branch}</span>
        </span>
      {/if}
    </div>

    <div class="field-group">
      <label class="label" for="prompt">{t("new.prompt")}{#if variant !== "draft"} <span class="optional">{t("new.optional")}</span>{/if}</label>
      <!-- svelte-ignore a11y_autofocus -->
      <textarea id="prompt" aria-describedby="prompt-hint" class="field" rows="4" autofocus use:focusNow bind:value={prompt} onkeydown={onKey} placeholder={t("new.promptPh")}></textarea>
      <p class="hint" id="prompt-hint">{variant === "draft" ? t("new.draftHint") : t("new.promptHint")}</p>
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

    {#if variant === "draft"}
      <!-- A draft gets its branch when it starts. -->
    {:else if project.git}
      <div class="field-group">
        <div class="branch-head">
          <span class="label">{t("new.branch")}</span>
          <div class="seg" role="radiogroup" aria-label={t("new.branch")}>
            <button type="button" role="radio" aria-checked={branchMode === "new"} class:on={branchMode === "new"} onclick={() => (branchMode = "new")}>{t("new.branchNew")}</button>
            <button type="button" role="radio" aria-checked={branchMode === "existing"} class:on={branchMode === "existing"} onclick={useExisting}>{t("new.branchExisting")}</button>
          </div>
        </div>
        {#if branchMode === "new"}
          <input
            id="branch"
            class="field mono"
            aria-label={t("new.branchNew")}
            bind:value={branch}
            oninput={() => (branchTouched = true)}
            placeholder={t("new.branchPh")}
            spellcheck="false"
          />
          {#if !branch.trim()}<p class="hint warn">{t("new.branchNeedName")}</p>{/if}
        {:else if branches === null}
          <div class="field mono muted-field">{t("new.branchLoading")}</div>
        {:else if branches.length === 0}
          <p class="hint warn">{t("new.branchNone", { base: project.base_branch })}</p>
        {:else}
          <select class="field mono" bind:value={existing} aria-label={t("new.branchExisting")}>
            {#each branches as b (b)}<option value={b}>{b}</option>{/each}
          </select>
        {/if}
        <p class="hint">{project.location.kind === "wsl" ? t("new.branchHintWsl") : project.location.kind === "local" ? t("new.branchHintLocal") : t("new.branchHintWin")}</p>
      </div>
    {:else}
      <p class="hint plain">{t("new.plainHint")}</p>
    {/if}

    {#if variant !== "draft"}
      <label class="check">
        <input type="checkbox" bind:checked={installDeps} />
        {t("new.install")}
      </label>
    {/if}

    {#if error}<p class="error" role="alert">{error}</p>{/if}

    <div class="actions">
      <button type="button" class="btn ghost" onclick={onClose}>{t("common.cancel")}</button>
      <button type="submit" class="btn primary" disabled={busy || (variant !== "draft" && branchMissing)}>
        {busy ? t("new.creating") : variant === "draft" ? t("new.draftSave") : variant === "start" ? t("new.start") : t("new.create")}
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
  .optional {
    font-weight: 400;
    color: var(--muted);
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
  .hint.warn {
    color: var(--amber);
  }
  .branch-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin-bottom: 8px;
  }
  .branch-head .label {
    margin: 0;
  }
  .seg {
    display: inline-flex;
    padding: 3px;
    border: 1px solid var(--line);
    border-radius: 9px;
    background: var(--bg);
  }
  .seg button {
    padding: 4px 11px;
    border: 0;
    border-radius: 6px;
    background: transparent;
    color: var(--muted);
    font-size: 12px;
    cursor: pointer;
    transition:
      background-color 120ms var(--ease),
      color 120ms var(--ease);
  }
  .seg button.on {
    background: var(--raised);
    color: var(--text);
  }
  .muted-field {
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
