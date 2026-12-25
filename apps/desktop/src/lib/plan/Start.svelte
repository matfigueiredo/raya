<script lang="ts">
  // A request, and the skill the agent follows with it.
  import "./plan.css";
  import { onMount, untrack } from "svelte";
  import { api, agentLabel, errorText, type Agent, type Project, type Skill, type Task, type UserSkill } from "../api";
  import { i18n, t } from "../i18n.svelte";
  import { settings } from "../settings.svelte";
  import Side from "./Side.svelte";
  import Talk, { type TalkState } from "./Talk.svelte";

  interface Props {
    project: Project;
    /** The terminal that gets the plan; none: the plan opens one. */
    task?: Task | null;
    text: string;
    talk: TalkState;
    onTalk: () => void;
    onPlan: (skill: Skill, agent: Agent) => Promise<void>;
    /** Any other choice: a common task, with this message. */
    onTask: (text: string) => void;
  }
  let { project, task = null, text = $bindable(), talk, onTalk, onPlan, onTask }: Props = $props();

  const LAST = "raya.skill";
  const last = localStorage.getItem(LAST) ?? "rasante";
  // A terminal without a skill is what is already there.
  let pick = $state(untrack(() => !!task) && last === "none" ? "rasante" : last);
  let agent = $state<Agent>(settings.default_agent === "shell" ? "claude" : settings.default_agent);
  let agents = $state<Agent[] | null>(null);
  let missing = $derived(!task && !!agents && !agents.length);
  let mine = $state<UserSkill[]>([]);
  let busy = $state(false);
  let error = $state("");
  const own = $derived(pick === "mergulho" || pick === "rasante");
  const chosen = $derived(mine.find((s) => `my:${s.name}` === pick));

  let form: HTMLFormElement;
  onMount(() => {
    // With the request written, the arrows choose the skill and Enter goes on.
    form.querySelector<HTMLElement>(text.trim() ? 'input[name="skill"]:checked' : "#ask")?.focus();
    const id = project.id;
    api.availableAgents(id).then((a) => {
      agents = a.filter((x) => x !== "shell");
      if (agents.length && !agents.includes(agent)) agent = agents[0];
    }, () => {});
    api.userSkills(id).then((s) => {
      mine = s;
      if (pick.startsWith("my:") && !s.some((x) => `my:${x.name}` === pick)) pick = "rasante";
    }, () => {});
  });

  async function go(e: SubmitEvent) {
    e.preventDefault();
    if (!text.trim() || busy) return;
    localStorage.setItem(LAST, pick);
    if (!own) return onTask(chosen ? `${text.trim()}\n\n${t("start.useSkill", { name: chosen.name })}` : text);
    busy = true;
    error = "";
    try {
      await onPlan(pick as Skill, agent);
    } catch (err) {
      error = errorText(err);
    } finally {
      busy = false;
    }
  }

  // ---------- Reading and rewriting one of Raya's skills ----------
  let method = $state<{ skill: Skill; text: string; mine: boolean } | null>(null);
  async function read() {
    const skill = pick as Skill;
    try {
      method = { skill, ...(await api.methodGet(skill, i18n.lang)) };
    } catch (err) {
      error = errorText(err);
    }
  }
  async function save(value: string) {
    if (!method) return;
    try {
      await api.methodSet(method.skill, value);
      method = null;
    } catch (err) {
      error = errorText(err);
    }
  }
  $effect(() => {
    void pick;
    untrack(() => (method = null));
  });
</script>

<div class="plan-screen">
  <form class="main" bind:this={form} onsubmit={go}>
    <div class="form">
      <div class="part">
        <label for="ask"><h1>{t("ask.what")}</h1></label>
        <textarea id="ask" class="box" rows="5" data-say bind:value={text} placeholder={t("ask.placeholder")}></textarea>
      </div>
      <fieldset>
        <legend><h2>{t("start.skill")}</h2></legend>
        <label class="row"><input type="radio" name="skill" value="mergulho" bind:group={pick} /><span class="text">Mergulho</span><span class="note">{t("start.mergulho")}</span></label>
        <label class="row"><input type="radio" name="skill" value="rasante" bind:group={pick} /><span class="text">Rasante</span><span class="note">{t("start.rasante")}</span></label>
        {#each mine as s (s.name)}
          <label class="row"><input type="radio" name="skill" value={`my:${s.name}`} bind:group={pick} /><span class="text">{s.name}</span><span class="note">{t("start.yours")}</span></label>
        {/each}
        {#if !task}<label class="row"><input type="radio" name="skill" value="none" bind:group={pick} /><span class="text">{t("start.none")}</span></label>{/if}
      </fieldset>
      {#if own && !task}
        <div class="part agent">
          <label for="plan-agent"><h2>{t("start.agent")}</h2></label>
          <select id="plan-agent" class="box" bind:value={agent}>
            {#each agents?.length ? agents : [agent] as a (a)}<option value={a}>{agentLabel[a]}</option>{/each}
          </select>
        </div>
      {/if}
      {#if own && missing}<p class="warn" role="alert">{t("start.noAgent")}</p>{/if}
      {#if error}<p class="warn" role="alert">{error}</p>{/if}
      <div class="acts">
        <button type="submit" class="btn primary" disabled={!text.trim() || busy || (own && missing)}>{busy ? t("start.opening") : t("ask.go")}</button>
        <Talk {talk} {onTalk} />
      </div>
    </div>
  </form>
  <Side label={t("start.about")}>
    {#if own}
      {@const k = pick as Skill}
      <h1>{k === "mergulho" ? "Mergulho" : "Rasante"}</h1>
      {#if method}
        <textarea class="box method mono" aria-label={t("start.skillText")} bind:value={method.text}></textarea>
        <div class="acts">
          <button type="button" class="btn primary" onclick={() => save(method!.text)}>{t("start.save")}</button>
          <button type="button" class="btn ghost" onclick={() => (method = null)}>{t("common.cancel")}</button>
          {#if method.mine}<button type="button" class="btn ghost" onclick={() => save("")}>{t("start.original")}</button>{/if}
        </div>
      {:else}
        <ul class="facts">
          {#each [1, 2, 3, 4] as n (n)}<li>{t(`start.${k}.${n}` as never)}</li>{/each}
        </ul>
        <p class="muted">{t("start.inside")}{#if k === "mergulho"}<br />{t("start.credit")}{/if}</p>
        <div class="acts"><button type="button" class="btn ghost" onclick={read}>{t("start.read")}</button></div>
      {/if}
    {:else if chosen}
      <h1>{chosen.name}</h1>
      {#if chosen.description}<p>{chosen.description}</p>{/if}
    {:else}
      <h1>{t("start.none")}</h1>
      <p>{t("start.noneAbout")}</p>
    {/if}
  </Side>
</div>

<style>
  fieldset {
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  legend {
    padding: 0;
  }
  .agent {
    max-width: 280px;
  }
  .method {
    flex: 1;
    min-height: 320px;
    font-size: 12px;
    resize: none;
  }
</style>
