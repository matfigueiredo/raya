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
  import AgentMark from "./AgentMark.svelte";
  import { api, agentLabel, errorText, hasGit, isMulti, locationLabel, type Agent, type Project, type Task } from "./api";
  import { settings } from "./settings.svelte";
  import { t, listOf, taskName } from "./i18n.svelte";

  interface Props {
    project: Project;
    /** "draft": jot a task down in Backlog (no agent, no branch yet). "start": start such a draft. */
    variant?: "new" | "draft" | "start";
    draftTask?: Task | null;
    /** Already written (or said) on the board: the message starts with it. */
    text?: string;
    /** A task already working right in this project's folder (its title), if any. */
    hereTask?: string | null;
    /** Tasks of this project the new one may wait for (started, with a branch of their own). */
    waitable?: Task[];
    onClose: () => void;
    onCreated: (task: Task) => void;
  }
  let { project, variant = "new", draftTask = null, text = "", hereTask = null, waitable = [], onClose, onCreated }: Props = $props();
  /** "": start now. A task id: wait in Backlog until that task reaches the base branch. */
  let after = $state("");
  const waiting = $derived(variant === "new" && after !== "");
  /** Written down for later (no branch, no folder yet): an idea, or a task that waits. */
  const asDraft = $derived(variant === "draft" || waiting);

  let prompt = $state(draftTask?.prompt || draftTask?.title || text);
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

  /** A folder that groups repositories: each task gets one worktree per repository, on one branch. */
  const multi = isMulti(project);
  const repoList = listOf((project.repos ?? []).map((r) => r.dir));
  let branchMissing = $derived(hasGit(project) && where === "own" && (branchMode === "new" ? !branch.trim() : !existing));

  // The agents installed on the project's side. Unknown (null) only the very first time; nothing waits on it.
  let installed = $state<Agent[] | null>(known.get(project.id) ?? null);
  // Gemini CLI now serves only enterprise licences and API keys (Antigravity took its place):
  // listed only where it is installed, or already this task's agent.
  const agentIds = $derived<Agent[]>(
    ["claude", "codex", "antigravity", "opencode", "copilot", "gemini", "shell"].filter(
      (id) => id !== "gemini" || installed?.includes("gemini") || draftTask?.agent === "gemini" || agent === "gemini",
    ) as Agent[],
  );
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
    return id === "shell" ? t("new.hint.noAgent") : `${t(`new.maker.${id}`)} · ${t(`new.signin.${id}`)}`;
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
  /** Closing while an installer runs would stop it halfway: the dialog stays until it ends.
   *  The same while the task is being created: its answer would land on whatever is open then. */
  function close() {
    if (install.state !== "running" && !busy) onClose();
  }

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (busy || (!asDraft && branchMissing)) return;
    if (variant !== "draft" && isMissing(agent)) {
      if (installCmd && install.state !== "running") runInstall();
      return;
    }
    if (asDraft && !prompt.trim()) {
      error = t("new.draftNeedsText");
      return;
    }
    // No message and the suggested name untouched: Raya picks a free name (tarefa, tarefa-2...).
    const autoBranch = !prompt.trim() && !branchTouched;
    busy = true;
    error = "";
    try {
      const chosen = !hasGit(project) || where === "here" ? null : branchMode === "existing" ? existing : autoBranch ? null : branch.trim();
      let task: Task;
      if (asDraft) {
        task = await api.createDraft({ project_id: project.id, prompt, agent, after: waiting ? after : null });
      } else if (variant === "start" && draftTask) {
        if (prompt !== draftTask.prompt || agent !== draftTask.agent) {
          // Kept on the card even if starting then fails (a branch that already exists, say).
          Object.assign(draftTask, await api.updateDraft(draftTask.id, draftTask.prompt === prompt ? draftTask.title : "", prompt, agent));
        }
        task = await api.startTask(draftTask.id, {
          branch: chosen,
          existing_branch: project.git && branchMode === "existing",
          install_deps: where === "own" && installDeps,
          in_project: hasGit(project) && where === "here",
        });
      } else {
        task = await api.createTask({
          project_id: project.id,
          prompt,
          agent,
          branch: chosen,
          existing_branch: project.git && branchMode === "existing",
          install_deps: where === "own" && installDeps,
          in_project: hasGit(project) && where === "here",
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

  /** Ctrl+Enter creates the task from anywhere in the dialog, as the button says. */
  function onKey(e: KeyboardEvent) {
    if (e.key === "Enter" && e.ctrlKey) {
      e.preventDefault();
      (e.currentTarget as HTMLFormElement).requestSubmit();
    }
  }
</script>

<Modal title={variant === "draft" ? t("new.draftTitle") : variant === "start" ? t("new.startTitle") : t("new.title")} width={940} onClose={close}>
  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <form onsubmit={submit} onkeydown={onKey}>
    <div class="where">
      <span class="proj">{project.name}</span>
      <span class="chip" class:wsl={project.location.kind === "wsl"}>{locationLabel(project.location)}</span>
      {#if project.git && where === "own" && branchMode === "new" && variant !== "draft"}
        <span class="from" use:tip={t("new.fromTip", { branch: project.base_branch })}>
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="12" r="2" /><path d="M6 7v10M6 9c0 3 3 3 10 3" /></svg>
          {t("new.from")} <span class="mono">{project.base_branch}</span>
        </span>
      {:else if multi && where === "own" && variant !== "draft"}
        <span class="from" use:tip={t("new.fromMultiTip", { list: listOf((project.repos ?? []).map((r) => `${r.dir}\u00a0←\u00a0${r.base_branch}`)) })}>
          <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" aria-hidden="true"><circle cx="6" cy="5" r="2" /><circle cx="6" cy="19" r="2" /><circle cx="18" cy="12" r="2" /><path d="M6 7v10M6 9c0 3 3 3 10 3" /></svg>
          {(project.repos?.length ?? 0) === 1 ? t("new.fromMulti1") : t("new.fromMulti", { n: project.repos?.length ?? 0 })}
        </span>
      {/if}
    </div>

    <!-- Two columns when the window has room: what to do and where on the left, the agents
         (the longest list) on the right, so everything fits without scrolling. -->
    <div class="cols">
      <div class="col">
    <div class="field-group">
      <label class="label" for="prompt">{t("new.prompt")}{#if variant !== "draft"} <span class="optional">{t("new.optional")}</span>{/if}</label>
      <!-- svelte-ignore a11y_autofocus -->
      <textarea id="prompt" aria-describedby="prompt-hint" class="field" rows="4" autofocus use:focusNow bind:value={prompt} placeholder={t("new.promptPh")}></textarea>
      <p class="hint" id="prompt-hint">{variant === "draft" ? t("new.draftHint") : t("new.promptHint")}</p>
    </div>

    {#if hasGit(project) && !asDraft}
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
              <small>{multi ? t("new.where.hereSubMulti") : t("new.where.hereSub")}</small>
            </span>
          </button>
        </div>
      </div>
    {/if}

    {#if asDraft}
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
    {:else if multi && where === "here"}
      <div class="here-box">
        <div class="here-path multi">
          <span class="mono path" title={project.location.path}>{project.location.path}</span>
          <span class="chips">
            {#each project.repos ?? [] as r (r.dir)}
              <span class="repo-chip mono"><svg width="11" height="11" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linejoin="round" aria-hidden="true"><path d="M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" /></svg>{r.dir}</span>
            {/each}
          </span>
        </div>
        <p class="hint">{t("new.where.hereInfoMulti", { list: repoList })}</p>
        {#if hereTask}<p class="hint warn">{t("new.where.hereBusy", { task: hereTask })}</p>{/if}
      </div>
    {:else if multi}
      <div class="field-group">
        <label class="label" for="branch">{t("new.branch")}</label>
        <input
          id="branch"
          class="field mono"
          bind:value={branch}
          oninput={() => (branchTouched = true)}
          placeholder={t("new.branchPh")}
          spellcheck="false"
        />
        {#if !branch.trim()}<p class="hint warn">{t("new.branchNeedName")}</p>{/if}
        <p class="hint">{t("new.branchHintMulti", { list: repoList })}</p>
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

      </div>
      <div class="col">
    <div class="field-group">
      <span class="label">{t("new.agent")}</span>
      <div class="agents" role="radiogroup" aria-label={t("new.agent")}>
        {#each agentIds as id (id)}
          <div class="arow" class:on={agent === id} class:sep={id === "shell"}>
            <button
              type="button"
              role="radio"
              aria-checked={agent === id}
              class="arow-main"
              class:missing={isMissing(id)}
              disabled={install.state === "running" && id !== install.agent}
              onclick={() => pick(id)}
            >
              <AgentMark agent={id} />
              <span class="agent-text">
                <span class="agent-name">{id === "shell" ? t("new.onlyTerminal") : agentLabel[id]}</span>
                <small>{hint(id)}</small>
              </span>
              <span class="arow-end">
                {#if install.state === "done" && install.agent === id}
                  <span class="pill ok">{t("new.installed")}</span>
                {:else if isMissing(id)}
                  <span class="pill warn">{t("new.missing.tag")}</span>
                {:else if id === settings.default_agent}
                  <span class="pill">{t("new.default")}</span>
                {/if}
                <span class="radio" aria-hidden="true"></span>
              </span>
            </button>
            {#if agent === id && variant !== "draft" && (isMissing(id) || (install.state !== "idle" && install.agent === id))}
              <div class="arow-more" class:ok={install.state === "done"} role="status">
                {#if install.state === "done"}
                  <p class="install-msg"><strong>{t("new.missing.done", { agent: agentLabel[id] })}</strong></p>
                {:else}
                  <p class="install-msg">
                    <strong>{install.state === "running" ? t("new.missing.installing", { agent: agentLabel[id] }) : t("new.missing.title", { agent: agentLabel[id], where: project.location.kind === "wsl" ? t("new.missing.wsl") : t("new.missing.here") })}</strong>
                    {#if install.state === "failed"}{t("new.missing.failed", { agent: agentLabel[id] })}
                    {:else if install.state === "idle" && noInstaller}{t("new.missing.noInstaller", { agent: agentLabel[id] })}
                    {:else if install.state === "idle" && installCmd}{t("new.missing.body")}{/if}
                  </p>
                  {#if installCmd}
                    <div class="cmd-row">
                      <code>{installCmd}</code>
                      <button type="button" class="btn ghost small" onclick={copyCmd}>
                        {#if copied}<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m5 12.5 4.5 4.5L19 7.5" /></svg>
                        {:else}<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" aria-hidden="true"><rect x="8" y="8" width="12" height="12" rx="2" /><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2" /></svg>{/if}
                        {t("new.missing.copy")}
                      </button>
                    </div>
                  {/if}
                {/if}
                {#if install.termId}
                  <div class="install-term" class:ended={install.state !== "running"}>
                    {#key install.termId}
                      <Terminal termId={install.termId} visible={true} focus={install.state === "running"} start={(cols, rows, ch) => api.agentInstall(project.id, install.agent, install.termId!, cols, rows, ch)} onFailed={() => (install = { ...install, state: "failed" })} />
                    {/key}
                  </div>
                {/if}
              </div>
            {/if}
          </div>
        {/each}
      </div>
    </div>

    {#if variant === "new" && project.git && waitable.length}
      <div class="field-group">
        <label class="label" for="after">{t("new.when")}</label>
        <select id="after" class="field" bind:value={after}>
          <option value="">{t("new.when.now")}</option>
          {#each waitable as w (w.id)}<option value={w.id}>{t("new.when.after", { task: taskName(w) })}</option>{/each}
        </select>
        {#if waiting}<p class="hint">{t("new.when.hint", { task: taskName(waitable.find((w) => w.id === after)), base: project.base_branch })}</p>{/if}
      </div>
    {/if}

    {#if !asDraft && where === "own"}
      <label class="check">
        <input type="checkbox" bind:checked={installDeps} />
        {t("new.install")}
      </label>
    {/if}
      </div>
    </div>

    {#if error}<p class="error" role="alert">{error}</p>{/if}

    <div class="actions">
      <button type="button" class="btn ghost" onclick={close} disabled={install.state === "running"}>{t("common.cancel")}</button>
      <button type="submit" class="btn primary" disabled={busy || (!asDraft && branchMissing) || (variant !== "draft" && isMissing(agent) && (installCmd === null || install.state === "running"))}>
        {busy ? t("new.creating") : variant === "draft" ? t("new.draftSave") : waiting && !isMissing(agent) ? t("new.waitSave") : isMissing(agent) ? (install.state === "running" ? t("new.missing.installing", { agent: agentLabel[agent] }) : install.state === "failed" ? t("new.missing.retry") : t("new.installAgent", { agent: agentLabel[agent] })) : variant === "start" ? t("new.start") : t("new.create")}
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
  .cols {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 20px;
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 18px;
    min-width: 0;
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
    margin-left: 4px;
    font-weight: 400;
    color: var(--muted);
  }
  textarea {
    resize: vertical;
    line-height: 1.55;
    font-size: 14px;
  }
  /* The agent list: one row each; a missing agent's installer opens inside its own row. */
  .agents {
    border: 1px solid var(--line-2);
    border-radius: 12px;
    background: var(--raised);
  }
  /* Rows round with the list (12 px outside, 11 inside its border), so the chosen row's ring,
     drawn over the list's own border, follows the corners instead of being cut by them. */
  .arow {
    position: relative;
    overflow: hidden;
  }
  .arow:first-child {
    border-top-left-radius: 11px;
    border-top-right-radius: 11px;
  }
  .arow:last-child {
    border-bottom-left-radius: 11px;
    border-bottom-right-radius: 11px;
  }
  .arow + .arow {
    border-top: 1px solid var(--line);
  }
  .arow.sep {
    border-top-color: var(--line-2);
  }
  .arow.on {
    z-index: 1;
    background: var(--mint-bg);
    box-shadow: 0 0 0 1px var(--mint);
    border-top-color: transparent;
  }
  .arow.on + .arow {
    border-top-color: transparent;
  }
  .arow-main {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 9px 14px;
    border: 0;
    background: none;
    color: var(--text-2);
    text-align: left;
    transition: background 120ms var(--ease);
  }
  .arow:not(.on) .arow-main:hover:not(:disabled) {
    background: rgba(255, 255, 255, 0.025);
  }
  .arow-main:focus-visible {
    outline: 2px solid var(--mint);
    outline-offset: -2px;
  }
  .arow.on .arow-main {
    color: var(--text);
  }
  .arow-main.missing:not(:disabled) .agent-text small {
    color: #858d9b;
  }
  .arow-main:disabled {
    opacity: 0.45;
  }
  .arow-end {
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 10px;
  }
  .pill {
    padding: 2px 8px;
    border-radius: 999px;
    border: 1px solid var(--line-2);
    color: var(--muted);
    font-size: 10.5px;
    font-weight: 600;
    white-space: nowrap;
  }
  .pill.warn {
    color: var(--amber);
    border-color: #4a3a20;
    background: #221c12;
  }
  .pill.ok {
    color: var(--mint);
    border-color: #2c4a3b;
  }
  .arow-more {
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 0 14px 14px 56px;
    animation: drop 180ms var(--ease);
  }
  .install-msg {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--text-2);
  }
  .install-msg strong {
    font-weight: 600;
    color: var(--text);
  }
  .arow-more.ok .install-msg strong {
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
    display: inline-flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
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
  .here-path.multi {
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
  }
  .here-path .path {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }
  .repo-chip {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--line);
    color: var(--text-2);
    font-size: 11.5px;
  }
  .repo-chip svg {
    color: var(--muted);
  }
  .branch-chip {
    padding: 2px 8px;
    border-radius: 6px;
    background: var(--blue-bg);
    color: var(--blue-text);
    font-size: 11.5px;
  }
  .arow.on .radio {
    border: 4.5px solid var(--mint);
  }
  .radio {
    width: 15px;
    height: 15px;
    margin-top: 1px;
    flex-shrink: 0;
    border-radius: 50%;
    border: 1.5px solid #5b6472;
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
  .agent-text small {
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
  /* Always in sight: when the window is too short for everything, the content scrolls behind
     the buttons instead of pushing them off the screen. */
  .actions {
    position: sticky;
    bottom: -24px;
    z-index: 3;
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin: -6px -26px -24px;
    padding: 14px 26px 20px;
    border-top: 1px solid var(--line);
    background: var(--panel-2);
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

  /* Layout by window size: after the rules above, which these adjust. */
  @media (min-width: 900px) {
    .cols {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
      gap: 26px;
    }
    /* The installer of a missing agent uses the column's whole width. */
    .arow-more {
      padding-left: 14px;
    }
  }
  /* A short window: the same content, tighter, so the buttons stay in sight. */
  @media (max-height: 720px) {
    form {
      gap: 14px;
    }
    .col {
      gap: 14px;
    }
    textarea {
      height: 78px;
    }
    .arow-main {
      padding-top: 6px;
      padding-bottom: 6px;
    }
  }
</style>
