<script lang="ts">
  import Modal from "./Modal.svelte";
  import { api, agentLabel, errorText, type Agent } from "./api";
  import { settings, saveSettings, applySettings, termFonts, uiFonts, voiceLanguages, termFontStack, type Settings } from "./settings.svelte";
  import { t } from "./i18n.svelte";
  import { updater, checkForUpdate, installUpdate } from "./updater.svelte";

  interface Props {
    onClose: () => void;
    onSaved: (msg: string, bad?: boolean) => void;
  }
  let { onClose, onSaved }: Props = $props();

  // Edits apply live so you see them; Cancel puts the old ones back.
  const before: Settings = { ...settings };

  // The voice model on disk (speech to text in the terminal), and taking it away.
  let voiceModel = $state<{ model: string | null; size_mb: number } | null>(null);
  api.voiceState().then((v) => (voiceModel = v), () => {});
  async function removeVoice() {
    try {
      await api.voiceRemove();
      voiceModel = { model: null, size_mb: 0 };
      onSaved(t("set.voiceRemoved"));
    } catch (e) {
      onSaved(errorText(e), true);
    }
  }
  let draft = $state<Settings>({ ...settings });

  $effect(() => {
    saveSettingsLocal({ ...draft });
  });

  function saveSettingsLocal(next: Settings) {
    Object.assign(settings, next);
    applySettings();
  }

  async function save() {
    try {
      await saveSettings({ ...draft });
      // Turned off: take Raya's hooks out of Antigravity's and Gemini CLI's settings, OpenCode's plugins and GitHub Copilot's hooks.
      if (before.agent_hooks && !draft.agent_hooks) await api.agentHooksRemove();
      onSaved(t("set.saved"));
      onClose();
    } catch (e) {
      onSaved(errorText(e), true);
    }
  }

  function cancel() {
    saveSettingsLocal(before);
    onClose();
  }

  // The address is fixed, so checking saves nothing: Cancel still takes every change back.
  function checkNow() {
    checkForUpdate(false);
  }

  const agents = $derived<Agent[]>(
    (["claude", "codex", "antigravity", "opencode", "copilot", "gemini", "shell"] as Agent[]).filter((a) => a !== "gemini" || draft.default_agent === "gemini"),
  );
</script>

<Modal title={t("set.title")} width={920} onClose={cancel}>
  <!-- Two columns when the window has room (how Raya looks and new tasks on the left, what it
       does in the background on the right), one on a narrow window; the buttons stay in sight. -->
  <div class="cols">
    <div class="col">
      <section>
        <h2>{t("set.secLook")}</h2>
        <div class="grid">
          <label class="label" for="lang">{t("set.language")}</label>
          <select id="lang" class="field" bind:value={draft.language}>
            <option value="auto">{t("set.lang.auto")}</option>
            <option value="pt">Português (Brasil)</option>
            <option value="en">English</option>
          </select>

          <label class="label" for="ui">{t("set.uiFont")}</label>
          <select id="ui" class="field" bind:value={draft.ui_font}>
            {#each uiFonts as f (f)}<option value={f}>{f === "system" ? t("set.system") : f}</option>{/each}
          </select>

          <label class="label" for="tf">{t("set.termFont")}</label>
          <select id="tf" class="field" bind:value={draft.term_font}>
            {#each termFonts as f (f)}<option value={f}>{f}</option>{/each}
          </select>

          <label class="label" for="ts">{t("set.termSize")}</label>
          <div class="size">
            <input id="ts" type="range" min="10" max="20" step="1" bind:value={draft.term_font_size} />
            <span class="mono">{draft.term_font_size}px</span>
          </div>

          <div class="preview mono" style="font-family: {termFontStack(draft.term_font)}; font-size: {draft.term_font_size}px" aria-label={t("set.preview")}>
            <span class="g">●</span> Editando src/api/payments.ts <span class="g">+48</span> <span class="r">−6</span><br />
            <span class="a">◐</span> npm test -- payments<br />
            0O 1lI {"{} [] => !== <="}
          </div>
        </div>
      </section>

      <section>
        <h2>{t("set.secTasks")}</h2>
        <div class="grid">
          <label class="label" for="agent">{t("set.defaultAgent")}</label>
          <select id="agent" class="field" bind:value={draft.default_agent}>
            {#each agents as a (a)}<option value={a}>{a === "shell" ? t("new.onlyTerminal") : agentLabel[a]}</option>{/each}
          </select>
        </div>
        <div class="toggles">
          <label class="toggle">
            <span id="t-deps">{t("set.installDeps")}</span>
            <button type="button" class="switch" role="switch" aria-checked={draft.install_deps} aria-labelledby="t-deps" onclick={() => (draft.install_deps = !draft.install_deps)}></button>
          </label>
        </div>
      </section>
    </div>

    <div class="col">
      <section>
        <h2>{t("set.secBehavior")}</h2>
        <div class="toggles">
          <label class="toggle">
            <span id="t-notif">{t("set.notifications")}<small>{t("set.notificationsHint")}</small></span>
            <button type="button" class="switch" role="switch" aria-checked={draft.notifications} aria-labelledby="t-notif" onclick={() => (draft.notifications = !draft.notifications)}></button>
          </label>
          <label class="toggle">
            <span id="t-hooks">{t("set.agentHooks")}<small>{t("set.agentHooksHint")}</small></span>
            <button type="button" class="switch" role="switch" aria-checked={draft.agent_hooks} aria-labelledby="t-hooks" onclick={() => (draft.agent_hooks = !draft.agent_hooks)}></button>
          </label>
          <details class="installs">
            <summary>{t("set.installs")}</summary>
            <!-- Kept in step with `hooks.rs`: every file Raya writes in the agents' own folders. -->
            <dl>
              <dt>{t("set.installsSkill")}</dt>
              <dd class="mono">~/.claude/skills/raya/SKILL.md</dd>
              <dd class="mono">~/.agents/skills/raya/SKILL.md</dd>
              <dt>{t("set.installsHooks")}</dt>
              <dd class="mono">~/.gemini/config/hooks.json</dd>
              <dd class="mono">~/.gemini/settings.json</dd>
              <dd class="mono">~/.config/opencode/plugins/raya-status.js</dd>
              <dd class="mono">~/.copilot/hooks/raya-status.json</dd>
            </dl>
            <p>{t("set.installsNote")}</p>
          </details>
          <label class="toggle">
            <span id="t-usage">{t("set.claudeUsage")}<small>{t("set.claudeUsageHint")}</small></span>
            <button type="button" class="switch" role="switch" aria-checked={draft.claude_usage} aria-labelledby="t-usage" onclick={() => (draft.claude_usage = !draft.claude_usage)}></button>
          </label>
          <label class="toggle" class:hidden={updater.store}>
            <span id="t-auto">{t("set.autoUpdate")}<small>{t("set.autoUpdateHint")}</small></span>
            <button type="button" class="switch" role="switch" aria-checked={draft.auto_update} aria-labelledby="t-auto" onclick={() => (draft.auto_update = !draft.auto_update)}></button>
          </label>
        </div>
      </section>

      <section>
        <h2>{t("set.secApp")}</h2>
        <div class="rows">
          {#if voiceModel?.model}
            <div class="updates">
              <div>
                <strong>{t("set.voice")}</strong>
                <span>{t(voiceModel.model === "light" ? "set.voiceLight" : "set.voiceBalanced", { mb: voiceModel.size_mb })}</span>
              </div>
              <button type="button" class="btn" onclick={removeVoice}>{t("set.voiceRemove")}</button>
            </div>
            <div class="updates">
              <div>
                <strong id="t-spoken">{t("set.voiceLanguage")}</strong>
                <span>{t("set.voiceLanguageHint")}</span>
              </div>
              <select class="field spoken" aria-labelledby="t-spoken" bind:value={draft.voice_language}>
                <option value="auto">{t("set.voiceLanguageAuto")}</option>
                {#each voiceLanguages as [id, name] (id)}<option value={id}>{name}</option>{/each}
              </select>
            </div>
          {/if}
          <div class="updates">
            <div>
              <strong>{t("set.updates")}</strong>
              <span>
                {t("set.version", { v: updater.current || "—" })}
                {#if updater.phase === "uptodate"} · {t("set.upToDate")}{/if}
                {#if updater.phase === "error"} · <span class="err">{t("set.updateError")}</span>{/if}
              </span>
            </div>
            {#if updater.store}
              <span class="store-note">{t("set.storeUpdates")}</span>
            {:else if updater.available}
              <button type="button" class="btn primary" onclick={installUpdate}>{t("upd.update")} {updater.available.version}</button>
            {:else}
              <button type="button" class="btn" disabled={updater.phase === "checking"} onclick={checkNow}>
                {updater.phase === "checking" ? t("set.checking") : t("set.check")}
              </button>
            {/if}
          </div>
        </div>
      </section>
    </div>
  </div>

  <div class="actions">
    <button type="button" class="btn ghost" onclick={cancel}>{t("common.cancel")}</button>
    <button type="button" class="btn primary" onclick={save}>OK</button>
  </div>
</Modal>

<style>
  .cols {
    display: grid;
    grid-template-columns: minmax(0, 1fr);
    gap: 18px;
  }
  .col {
    display: flex;
    flex-direction: column;
    gap: 18px;
    min-width: 0;
  }
  section {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  h2 {
    margin: 0;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }
  .rows {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }
  .grid {
    display: grid;
    grid-template-columns: 150px minmax(0, 1fr);
    gap: 12px 16px;
    align-items: center;
  }
  .grid .label {
    margin: 0;
  }
  .size {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .size input {
    flex: 1;
  }
  .preview {
    grid-column: 1 / -1;
    padding: 12px 14px;
    border: 1px solid var(--line);
    border-radius: 10px;
    background: var(--term);
    color: var(--text-2);
    line-height: 1.6;
    font-variant-ligatures: none;
  }
  .g {
    color: var(--mint);
  }
  .r {
    color: var(--red);
  }
  .a {
    color: var(--amber);
  }
  .toggles {
    display: flex;
    flex-direction: column;
    border: 1px solid var(--line);
    border-radius: 12px;
    overflow: hidden;
  }
  .toggle {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 12px 14px;
    color: var(--text-2);
    line-height: 1.45;
    cursor: pointer;
  }
  .toggle + .toggle,
  .installs + .toggle {
    border-top: 1px solid var(--line);
  }
  .installs {
    padding: 0 14px 12px;
    color: var(--muted);
    font-size: 12px;
    line-height: 1.5;
  }
  .installs summary {
    width: fit-content;
    color: var(--text-2);
    cursor: pointer;
  }
  .installs dl,
  .installs p {
    margin: 8px 0 0;
  }
  .installs dt:not(:first-child) {
    margin-top: 8px;
  }
  .installs dd {
    margin: 0;
    color: var(--text-2);
    overflow-wrap: anywhere;
  }
  .toggle small {
    display: block;
    color: var(--muted);
    font-size: 11.5px;
  }
  .toggle.hidden {
    display: none;
  }
  .store-note {
    color: var(--muted);
    font-size: 12.5px;
    text-align: right;
  }
  .updates {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 12px 14px;
    border: 1px solid var(--line);
    border-radius: 12px;
  }
  .updates > div {
    display: flex;
    flex-direction: column;
    gap: 2px;
    font-size: 12px;
    color: var(--muted);
  }
  .updates strong {
    color: var(--text-2);
    font-size: 13px;
    font-weight: 500;
  }
  .updates .btn {
    height: 34px;
    flex-shrink: 0;
  }
  .updates .spoken {
    width: 150px;
    flex-shrink: 0;
  }
  .err {
    color: var(--red);
  }
  /* Always in sight: on a short window the settings scroll behind the buttons. */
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
    min-width: 88px;
  }
  @media (min-width: 900px) {
    .cols {
      grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
      gap: 26px;
    }
  }
  @media (max-height: 720px) {
    .preview {
      padding: 8px 12px;
      line-height: 1.45;
    }
    .toggle {
      padding: 9px 12px;
    }
  }
</style>
