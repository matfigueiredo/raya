<script lang="ts" module>
  import type { Agent as AgentId } from "./api";
  /** Agents found per project, kept for the session: the dialog shows them at once and checks again behind. */
  const known = new Map<string, AgentId[]>();
</script>

<script lang="ts">
  import { onDestroy } from "svelte";
  import { listen } from "@tauri-apps/api/event";
  import { tip } from "./tip";
  import Modal from "./Modal.svelte";
  import Terminal from "./Terminal.svelte";
  import { api, agentLabel, errorText, locationLabel, type Agent, type Project, type Task } from "./api";
  import { settings } from "./settings.svelte";
  import { t } from "./i18n.svelte";

  interface Props {
    project: Project;
    /** "draft": jot a task down in Backlog (no agent, no branch yet). "start": start such a draft. */
    variant?: "new" | "draft" | "start";
    draftTask?: Task | null;
    /** A task already working right in this project's folder (its title), if any. */
    hereTask?: string | null;
    onClose: () => void;
    onCreated: (task: Task) => void;
  }
  let { project, variant = "new", draftTask = null, hereTask = null, onClose, onCreated }: Props = $props();

  let prompt = $state(draftTask?.prompt || draftTask?.title || "");
  let agent = $state<Agent>(draftTask?.agent ?? settings.default_agent);
  let agentTouched = false;
  let branch = $state("");
  let branchTouched = $state(false);
  let installDeps = $state(settings.install_deps);
  let busy = $state(false);
  let error = $state("");

  /** Same rule as the core's `task_slug`: at most four words, without the little ones. */
  const SMALL = new Set(["a", "o", "as", "os", "um", "uma", "de", "do", "da", "dos", "das", "e", "em", "no", "na", "nos", "nas", "para", "pra", "por", "com", "que", "the", "an", "of", "to", "in", "on", "for", "and", "with", "at", "by", "is"]);
  function slugify(s: string): string {
    const line = (s.split("\n").find((l) => l.trim()) ?? "").trim().slice(0, 60);
    const all = line
      .normalize("NFD")
      .replace(/[\u0300-\u036f]/g, "")
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "");
    // Like the core's `slugify`: whole words up to 40 characters.
    let capped = "";
    for (const w of all.split("-")) {
      if (capped.length + w.length + 1 > 40) break;
      capped = capped ? `${capped}-${w}` : w;
    }
    const full = capped || "tarefa";
    let words = full.split("-").filter((w) => w && !SMALL.has(w));
    if (!words.length) words = full.split("-").filter(Boolean);
    let out = "";
    for (const w of words.slice(0, 4)) {
      if (out && out.length + w.length + 1 > 32) break;
      out = out ? `${out}-${w}` : w;
    }
    return out || "tarefa";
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
  /** "own": a worktree and branch of its own. "here": right in the project folder, on its current branch. */
  const whereKey = `raya.where.${project.id}`;
  let where = $state<"own" | "here">(localStorage.getItem(whereKey) === "here" ? "here" : "own");
  function setWhere(w: "own" | "here") {
    where = w;
    localStorage.setItem(whereKey, w);
  }
  let current = $state<string | null>(null);
  $effect(() => {
    if (where === "here" && current === null && project.git) {
      api
        .currentBranch(project.id)
        .then((b) => (current = b))
        .catch(() => (current = project.base_branch));
    }
  });

  let branchMissing = $derived(project.git && where === "own" && (branchMode === "new" ? !branch.trim() : !existing));

  const agentIds: Agent[] = ["claude", "codex", "gemini", "opencode", "copilot", "shell"];
  // The agents installed on the project's side. Unknown (null) only the very first time; nothing waits on it.
  let installed = $state<Agent[] | null>(known.get(project.id) ?? null);
  if (installed && agent !== "shell" && !installed.includes(agent) && installed.length) agent = installed[0];
  $effect(() => {
    api
      .availableAgents(project.id)
      .then((list) => {
        known.set(project.id, list);
        installed = list;
        // The usual agent is not installed here: start on one that is, unless the user chose.
        if (!agentTouched && install.state === "idle" && agent !== "shell" && !list.includes(agent) && list.length) agent = list[0];
      })
      .catch(() => {});
  });
  function pick(id: Agent) {
    agent = id;
    agentTouched = true;
    if (install.state !== "running") install = { state: "idle", agent: id };
  }

  function isMissing(id: Agent) {
    return id !== "shell" && installed !== null && !installed.includes(id);
  }
  function hint(id: Agent): string {
    return id === "shell" ? t("new.hint.noAgent") : t(`new.maker.${id}`);
  }
  // Installing a missing agent: its official installer runs in a terminal inside this dialog.
  let installCmd = $state<string | null>(null);
  /** The installer command was asked for and there is none (or it could not be read). */
  let noInstaller = $state(false);
  $effect(() => {
    const a = agent;
    installCmd = null;
    noInstaller = false;
    if (!isMissing(a)) return;
    api
      .agentInstallCommand(project.id, a)
      .then((c) => {
        if (agent !== a) return;
        installCmd = c;
        noInstaller = !c;
      })
      .catch(() => {
        if (agent === a) noInstaller = true;
      });
  });
  let install = $state<{ state: "idle" | "running" | "done" | "failed"; agent: Agent; termId?: string }>({ state: "idle", agent });
  let copied = $state(false);
  function copyCmd() {
    if (!installCmd) return;
    navigator.clipboard?.writeText(installCmd).then(() => {
      copied = true;
      setTimeout(() => (copied = false), 1400);
    });
  }
  function runInstall() {
    agentTouched = true;
    install = { state: "running", agent, termId: `install-${Date.now().toString(36)}` };
  }
  const stopListening = listen<{ id: string }>("pty-exit", (ev) => {
    if (install.state !== "running" || ev.payload.id !== install.termId) return;
    const which = install.agent;
    api
      .availableAgents(project.id)
      .then((list) => {
        known.set(project.id, list);
        installed = list;
        install = { ...install, state: list.includes(which) ? "done" : "failed" };
      })
      .catch(() => (install = { ...install, state: "failed" }));
  });
  onDestroy(() => {
    stopListening.then((u) => u()).catch(() => {});
  });
  /** Closing while an installer runs would stop it halfway: the dialog stays until it ends. */
  function close() {
    if (install.state !== "running") onClose();
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (busy || (variant !== "draft" && branchMissing)) return;
    if (variant !== "draft" && isMissing(agent)) {
      if (installCmd && install.state !== "running") runInstall();
      return;
    }
    if (variant === "draft" && !prompt.trim()) {
      error = t("new.draftNeedsText");
      return;
    }
    // No message and the suggested name untouched: Raya picks a free name (tarefa, tarefa-2...).
    const autoBranch = !prompt.trim() && !branchTouched;
    busy = true;
    error = "";
    try {
      const chosen = !project.git || where === "here" ? null : branchMode === "existing" ? existing : autoBranch ? null : branch.trim();
      let task: Task;
      if (variant === "draft") {
        task = await api.createDraft({ project_id: project.id, prompt, agent });
      } else if (variant === "start" && draftTask) {
        if (prompt !== draftTask.prompt || agent !== draftTask.agent) {
          // Kept on the card even if starting then fails (a branch that already exists, say).
          Object.assign(draftTask, await api.updateDraft(draftTask.id, draftTask.prompt === prompt ? draftTask.title : "", prompt, agent));
        }
        task = await api.startTask(draftTask.id, {
          branch: chosen,
          existing_branch: project.git && branchMode === "existing",
          install_deps: where === "own" && installDeps,
          in_project: project.git && where === "here",
        });
      } else {
        task = await api.createTask({
          project_id: project.id,
          prompt,
          agent,
          branch: chosen,
          existing_branch: project.git && branchMode === "existing",
          install_deps: where === "own" && installDeps,
          in_project: project.git && where === "here",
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

<Modal title={variant === "draft" ? t("new.draftTitle") : variant === "start" ? t("new.startTitle") : t("new.title")} width={640} onClose={close}>
  <form onsubmit={submit}>
    <div class="where">
      <span class="proj">{project.name}</span>
      <span class="chip" class:wsl={project.location.kind === "wsl"}>{locationLabel(project.location)}</span>
      {#if project.git && where === "own" && branchMode === "new" && variant !== "draft"}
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
            class:missing={isMissing(id)}
            disabled={install.state === "running" && id !== install.agent}
            onclick={() => pick(id)}
          >
            <span class="radio" aria-hidden="true"></span>
            <span class="agent-text">
              <span class="agent-name">{id === "shell" ? t("new.onlyTerminal") : agentLabel[id]}</span>
              <small>{hint(id)}</small>
            </span>
            {#if isMissing(id)}<span class="tag">{t("new.missing.tag")}</span>{/if}
          </button>
        {/each}
      </div>
      {#if variant !== "draft" && (isMissing(agent) || (install.state !== "idle" && install.agent === agent))}
        <div class="missing-box" class:ok={install.state === "done"} role="status">
          {#if install.state === "done"}
            <strong>{t("new.missing.done", { agent: agentLabel[agent] })}</strong>
          {:else}
            <strong>{install.state === "running" ? t("new.missing.installing", { agent: agentLabel[agent] }) : t("new.missing.title", { agent: agentLabel[agent], where: project.location.kind === "wsl" ? t("new.missing.wsl") : t("new.missing.here") })}</strong>
            {#if install.state === "failed"}<span>{t("new.missing.failed", { agent: agentLabel[agent] })}</span>
            {:else if install.state === "idle" && noInstaller}<span>{t("new.missing.noInstaller", { agent: agentLabel[agent] })}</span>
            {:else if install.state === "idle" && installCmd}<span>{t("new.missing.body")}</span>{/if}
            {#if installCmd}
              <div class="cmd-row">
                <code>{installCmd}</code>
                <button type="button" class="btn ghost small" onclick={copyCmd}>{copied ? "✓" : t("new.missing.copy")}</button>
              </div>
            {/if}
          {/if}
          {#if install.termId}
            <div class="install-term" class:ended={install.state !== "running"}>
              {#key install.termId}
                <Terminal termId={install.termId} visible={true} focus={install.state === "running"} start={(cols, rows, ch) => api.agentInstall(project.id, install.agent, install.termId!, cols, rows, ch)} />
              {/key}
            </div>
          {/if}
        </div>
      {/if}
    </div>

    {#if project.git && variant !== "draft"}
      <div class="field-group">
        <span class="label">{t("new.where")}</span>
        <div class="where-pick" role="radiogroup" aria-label={t("new.where")}>
          <button type="button" role="radio" aria-checked={where === "own"} class="place" class:on={where === "own"} onclick={() => setWhere("own")}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="12" r="2" /><path d="M6 7v10M6 9c0 3 3 3 10 3" /></svg>
            <span class="agent-text">
              <span class="agent-name">{t("new.where.own")}</span>
              <small>{t("new.where.ownSub")}</small>
            </span>
          </button>
          <button type="button" role="radio" aria-checked={where === "here"} class="place" class:on={where === "here"} onclick={() => setWhere("here")}>
            <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>
            <span class="agent-text">
              <span class="agent-name">{t("new.where.here")}</span>
              <small>{t("new.where.hereSub")}</small>
            </span>
          </button>
        </div>
      </div>
    {/if}

    {#if variant === "draft"}
      <!-- A draft gets its branch when it starts. -->
    {:else if project.git && where === "here"}
      <div class="here-box">
        <div class="here-path">
          <span class="mono">{project.location.path}</span>
          <span class="branch-chip mono">{current ?? "…"}</span>
        </div>
        <p class="hint">{t("new.where.hereInfo", { branch: current ?? project.base_branch })}</p>
        {#if hereTask}<p class="hint warn">{t("new.where.hereBusy", { task: hereTask })}</p>{/if}
      </div>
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

    {#if variant !== "draft" && where === "own"}
      <label class="check">
        <input type="checkbox" bind:checked={installDeps} />
        {t("new.install")}
      </label>
    {/if}

    {#if error}<p class="error" role="alert">{error}</p>{/if}

    <div class="actions">
      <button type="button" class="btn ghost" onclick={close} disabled={install.state === "running"}>{t("common.cancel")}</button>
      <button type="submit" class="btn primary" disabled={busy || (variant !== "draft" && branchMissing) || (variant !== "draft" && isMissing(agent) && (installCmd === null || install.state === "running"))}>
        {busy ? t("new.creating") : variant === "draft" ? t("new.draftSave") : isMissing(agent) ? (install.state === "running" ? t("new.missing.installing", { agent: agentLabel[agent] }) : install.state === "failed" ? t("new.missing.retry") : t("new.installAgent", { agent: agentLabel[agent] })) : variant === "start" ? t("new.start") : t("new.create")}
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
  .agent {
    position: relative;
  }
  .agent:hover:not(:disabled) {
    border-color: #4a5260;
  }
  .agent.missing:not(.on) .agent-text,
  .agent:disabled {
    opacity: 0.6;
  }
  .tag {
    position: absolute;
    top: 8px;
    right: 8px;
    padding: 1px 6px;
    border-radius: 5px;
    background: var(--raised);
    border: 1px solid var(--line-2);
    color: var(--muted);
    font-size: 10px;
    font-weight: 600;
  }
  .missing-box {
    margin-top: 10px;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 12px 14px;
    border-radius: 10px;
    background: #221c12;
    border: 1px solid #3a2f1c;
    font-size: 12.5px;
    color: var(--text-2);
    animation: drop 180ms var(--ease);
  }
  .missing-box.ok {
    background: var(--mint-bg);
    border-color: #2c4a3b;
  }
  .missing-box.ok strong {
    color: var(--mint);
  }
  .install-term {
    height: 170px;
    margin-top: 6px;
    padding: 6px 4px 6px 8px;
    border-radius: 8px;
    background: var(--term);
    overflow: hidden;
  }
  .install-term.ended {
    opacity: 0.85;
  }
  .missing-box strong {
    color: var(--amber);
    font-weight: 600;
  }
  .cmd-row {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 2px;
  }
  .cmd-row code {
    flex: 1;
    min-width: 0;
    padding: 7px 10px;
    border-radius: 7px;
    background: var(--bg);
    font-family: var(--mono);
    font-size: 12px;
    color: var(--text);
    overflow-x: auto;
    white-space: nowrap;
  }
  .btn.small {
    height: 30px;
    padding: 0 12px;
    font-size: 12px;
  }
  @keyframes drop {
    from {
      opacity: 0;
      transform: translateY(-4px);
    }
  }
  .where-pick {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }
  .place {
    display: flex;
    align-items: flex-start;
    gap: 10px;
    padding: 12px;
    border: 1px solid var(--line-2);
    border-radius: 10px;
    background: var(--raised);
    color: var(--muted);
    text-align: left;
  }
  .place:hover {
    border-color: #4a5260;
  }
  .place.on {
    border-color: var(--mint);
    background: var(--mint-bg);
    color: var(--mint);
  }
  .place.on .agent-name {
    color: var(--text);
  }
  .place svg {
    flex-shrink: 0;
    margin-top: 1px;
  }
  .here-box {
    margin-top: -8px;
    padding: 12px 14px;
    border-radius: 10px;
    background: var(--raised);
  }
  .here-box .hint {
    margin-top: 6px;
  }
  .here-path {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 10px;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .branch-chip {
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--blue-bg);
    color: var(--blue-text);
    font-size: 11.5px;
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
