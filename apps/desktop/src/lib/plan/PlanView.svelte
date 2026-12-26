<script lang="ts">
  // One plan, from the first question to the last task merged. What to decide comes first; the
  // map shows the tasks; the right side holds what is known, or the task picked on the map.
  import "./plan.css";
  import { onMount, untrack } from "svelte";
  import { api, agentLabel, type Agent, type Plan, type PlanTask, type Status, type Task } from "../api";
  import { t } from "../i18n.svelte";
  import { compare, layout, line, NODE, spoke, waitsUser, without } from "./map";
  import { draftOf, sawTalk } from "./drafts.svelte";
  import Conversation from "./Conversation.svelte";
  import Notes from "./Notes.svelte";
  import Questions from "./Questions.svelte";
  import Side from "./Side.svelte";
  import Talk, { type TalkState } from "./Talk.svelte";

  interface Props {
    plan: Plan;
    tasks: Task[];
    statuses: Record<string, Status>;
    base: string;
    /** The interviewer's terminal is open. */
    leadOpen: boolean;
    talk: TalkState;
    onTalk: () => void;
    /** Where dictated words go while this plan is on screen, and after (its message to the agent). */
    onSink: (sink: (text: string) => void) => void;
    onNote: (text: string, files: string[], send: boolean) => Promise<boolean>;
    onNoteSend: (id: string) => Promise<boolean>;
    onNoteRemove: (id: string) => void;
    onPickFiles: () => Promise<string[]>;
    onImage: (bytes: Uint8Array, ext: string) => Promise<string>;
    onAnswer: (answers: Record<string, string>) => Promise<boolean>;
    onSay: (text: string) => Promise<boolean>;
    onStart: (tasks: PlanTask[], proofs: string[], answers: Record<string, string>) => Promise<boolean>;
    onFinding: (answer: string, keep: boolean) => Promise<boolean>;
    onChange: (apply: boolean) => Promise<boolean>;
    onOpen: (taskId: string) => void;
    onStartTask: (taskId: string) => void;
    /** Its terminal, with what it changed beside it. */
    onChanges: (taskId: string) => void;
    /** The right column is closed. */
    closed: boolean;
    onShowSide: () => void;
  }
  let { plan, tasks, statuses, base, leadOpen, talk, onTalk, onSink, onNote, onNoteSend, onNoteRemove, onPickFiles, onImage, onAnswer, onSay, onStart, onFinding, onChange, onOpen, onStartTask, onChanges, closed, onShowSide }: Props = $props();

  let d = $derived(draftOf(plan));
  let busy = $state(false);
  /** Runs one decision at a time; true when it went through. */
  async function act(run: () => Promise<boolean>): Promise<boolean> {
    if (busy) return false;
    busy = true;
    try {
      return await run();
    } finally {
      busy = false;
    }
  }

  const big = $derived(plan.skill === "mergulho");
  let pending = $derived(plan.questions.filter((q) => q.answer === null));
  let decided = $derived(plan.questions.filter((q) => q.answer !== null));
  let finding = $derived(plan.finding ?? null);
  let findingOpen = $derived(!!finding && finding.question.answer === null);
  /** The interviewer stopped in its terminal for something other than this screen. */
  let leadStuck = $derived(statuses[plan.lead] === "waiting" && !waitsUser(plan));

  // The option the agent recommends starts picked; the tasks to edit follow what it sent.
  $effect(() => {
    const asked = finding ? [...pending, finding.question] : pending;
    const from = JSON.stringify(plan.tasks);
    untrack(() => {
      for (const q of asked) if (d.pick[q.id] === undefined && !d.own[q.id]) d.pick[q.id] = q.recommended ?? (q.options.length ? 0 : "own");
      if (plan.phase === "ready" && d.from !== from) {
        d.from = from;
        d.tasks = plan.tasks.map((x) => ({ ...x, proofs: [...x.proofs], after: [...x.after], agent: x.agent ?? plan.agent }));
      }
    });
  });

  const said = (q: Plan["questions"][number]): string => {
    const p = d.pick[q.id];
    return p === "own" || p === undefined ? (d.own[q.id] ?? "").trim() : (q.options[p]?.text ?? "");
  };
  let answers = $derived(Object.fromEntries(pending.map((q) => [q.id, said(q)])));
  let answered = $derived(pending.every((q) => answers[q.id]));
  /** A new round reuses the ids: what was picked for the last one must not stay. */
  function forget(ids: string[]) {
    for (const id of ids) {
      delete d.pick[id];
      delete d.own[id];
    }
  }

  async function sendAnswers(e: SubmitEvent) {
    e.preventDefault();
    if (!answered) return;
    const ids = pending.map((q) => q.id);
    if (await act(() => onAnswer({ ...answers }))) forget(ids);
  }
  async function sendFinding(e: SubmitEvent) {
    e.preventDefault();
    if (!finding || !said(finding.question)) return;
    if (await act(() => onFinding(said(finding!.question), d.keep))) forget(["found"]);
  }
  async function say(e: SubmitEvent) {
    e.preventDefault();
    if (!d.say.trim()) return;
    if (await act(() => onSay(d.say.trim()))) {
      d.say = "";
      told = true;
    }
  }
  /** What the user asked for went to the agent; until the next thing it shows. */
  let told = $state(false);
  $effect(() => {
    void [plan.phase, plan.questions.length, plan.tasks.length, plan.proposal, spoke(plan)];
    untrack(() => (told = false));
  });

  // ---------- The conversation ----------
  /** Rasante, started, and there is talk since: the agent delivered, or is at what was said next. */
  let since = $derived(plan.skill === "rasante" && plan.phase === "running" && (plan.talk?.length ?? 0) > plan.before);
  let talkNow = $derived(since ? plan.talk.slice(plan.before) : (plan.talk ?? []));
  let talkBefore = $derived(since ? plan.talk.slice(0, plan.before) : []);
  /** The agent ended its turn and nothing of it came here: what it said is in its terminal. */
  let silent = $state(false);
  $effect(() => {
    silent = false;
    if (statuses[plan.lead] !== "done" || spoke(plan)) return;
    // Its words may come a moment after its status.
    const id = setTimeout(() => (silent = true), 2500);
    return () => clearTimeout(id);
  });
  let main = $state<HTMLElement>();
  let heard = untrack(() => plan.talk?.length ?? 0);
  $effect(() => {
    sawTalk(plan);
    const n = plan.talk?.length ?? 0;
    if (n === heard) return;
    const next = n > heard && n > 1;
    heard = n;
    // A new message is read from its beginning; the ones before it stay above.
    if (next) requestAnimationFrame(() => main?.querySelector(".now > .talk > :last-child")?.scrollIntoView({ block: "start" }));
  });

  // ---------- Rasante ----------
  let proofs = $derived([...plan.proofs.filter((p) => !d.drop[p]), ...(d.proof.trim() ? [d.proof.trim()] : [])]);
  async function startSmall(e: SubmitEvent) {
    e.preventDefault();
    if (proofs.length && answered) await act(() => onStart([], proofs, { ...answers }));
  }

  // ---------- The map ----------
  let ready = $derived(big && plan.phase === "ready");
  let shown = $derived(ready ? d.tasks.map((task) => ({ task, change: null })) : plan.proposal ? compare(plan.tasks, plan.proposal) : plan.tasks.map((task) => ({ task, change: null })));
  let places = $derived(layout(shown.map((s) => s.task)));
  let mapW = $derived(Math.max(0, ...Object.values(places).map((p) => p.x)) + NODE.w);
  let mapH = $derived(Math.max(0, ...Object.values(places).map((p) => p.y)) + NODE.h);
  let picked = $state("");
  let current = $derived(shown.find((s) => s.task.key === picked) ?? null);
  const card = (x: PlanTask) => tasks.find((k) => k.id === x.task_id) ?? null;
  const titleOf = (key: string) => shown.find((s) => s.task.key === key)?.task.title || t("plan.untitled");
  const holding = (x: PlanTask) => x.after.filter((a) => shown.some((s) => s.task.key === a && !s.task.landed));
  function standing(x: PlanTask, change: string | null): { text: string; warn: boolean } {
    if (change) return { text: t(`plan.change.${change}` as never), warn: true };
    const c = card(x);
    const agent = agentLabel[c?.agent ?? x.agent ?? plan.agent];
    if (ready) return { text: agent, warn: false };
    if (x.landed) return { text: t("plan.landed", { base }), warn: false };
    if (finding && finding.by === x.task_id && findingOpen) return { text: t("status.waiting"), warn: true };
    if (!c) return { text: t("plan.gone"), warn: false };
    if (c.draft) return { text: holding(x).length ? t("plan.queued") : t("raias.notStarted"), warn: false };
    const st = statuses[c.id] ?? "idle";
    return { text: `${agent}, ${t(`status.${st}`)}`, warn: st === "waiting" };
  }
  let agentsNow = $derived(d.tasks.length);
  let titled = $derived(d.tasks.length > 0 && d.tasks.every((x) => x.title.trim()));

  function add() {
    let n = d.tasks.length + 1;
    while (d.tasks.some((x) => x.key === `u${n}`)) n++;
    d.tasks.push({ key: `u${n}`, title: "", what: "", proofs: [], after: [], agent: plan.agent, task_id: null, base: "", landed: false });
    picked = `u${n}`;
  }
  const lines = (text: string) => text.split("\n").map((x) => x.trim()).filter(Boolean);
  async function startBig() {
    if (titled) await act(() => onStart($state.snapshot(d.tasks) as PlanTask[], [], {}));
  }

  // ---------- The app a task is running, inside the plan ----------
  let preview = $state<{ port: number; up: boolean | null } | null>(null);
  async function look(port: number) {
    preview = { port, up: null };
    const up = await api.portOpen(port).catch(() => false);
    if (preview?.port === port) preview.up = up;
  }

  // ---------- Voice: into the field last used here, or the one to tell the agent something ----------
  let root: HTMLElement;
  let last: HTMLInputElement | HTMLTextAreaElement | null = null;
  /** The microphone of a form writes in that form. */
  function talkIn(button: HTMLElement) {
    const form = button.closest("form");
    if (talk.phase === "idle" && form && !(last && form.contains(last))) last = form.querySelector("[data-say]");
    onTalk();
  }
  function sink(text: string) {
    const el = last?.isConnected ? last : root?.querySelector<HTMLTextAreaElement>("textarea[data-say]");
    if (!el) return;
    if (el.closest("aside")) onShowSide();
    el.value = el.value.trim() ? `${el.value.trimEnd()} ${text}` : text;
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.focus();
  }
  onMount(() => {
    onSink(sink);
    const draft = d;
    return () => onSink((text) => (draft.note = draft.note.trim() ? `${draft.note.trimEnd()} ${text}` : text));
  });
</script>

{#snippet facts(title: string, list: { text: string; source: string }[])}
  {#if list.length}
    <section>
      <h2>{title}</h2>
      <ul class="facts">{#each list as f, i (i)}<li>{f.text}{#if f.source}<div class="muted">{f.source}</div>{/if}</li>{/each}</ul>
    </section>
  {/if}
{/snippet}

{#snippet answersList()}
  {#if decided.length}
    <section>
      <h2>{t("plan.decided")}</h2>
      <ul class="facts">{#each decided as q (q.id)}<li>{q.text}<div class="muted">{q.answer}</div></li>{/each}</ul>
    </section>
  {/if}
{/snippet}

{#snippet sayForm(label: string, button: string)}
  <form class="part" onsubmit={say}>
    <label for="plan-say"><h2>{label}</h2></label>
    <textarea id="plan-say" class="box" rows="2" data-say placeholder={t("ask.placeholder")} bind:value={d.say}></textarea>
    <div class="acts">
      <button type="submit" class="btn" disabled={busy || !d.say.trim()}>{button}</button>
      <Talk {talk} onTalk={talkIn} />
    </div>
    <p class="muted" role="status">{told ? t("plan.told") : ""}</p>
  </form>
{/snippet}

{#snippet goOn()}
  <form class="part" onsubmit={say}>
    <label for="plan-say"><h2>{t("ask.go")}</h2></label>
    <textarea
      id="plan-say"
      class="box"
      rows="3"
      data-say
      placeholder={t("plan.goOn")}
      bind:value={d.say}
      onkeydown={(e) => {
        if (e.key !== "Enter" || e.shiftKey || e.isComposing) return;
        e.preventDefault();
        e.currentTarget.form?.requestSubmit();
      }}
    ></textarea>
    <div class="acts">
      <button type="submit" class="btn" class:primary={!since} disabled={busy || !d.say.trim()}>{t("plan.send")}</button>
      <Talk {talk} onTalk={talkIn} />
    </div>
  </form>
{/snippet}

{#snippet earlier(list: Plan["talk"], open: boolean)}
  {#if list?.length}
    <details {open}><summary>{t("plan.talk")}</summary><Conversation talk={list} /></details>
  {/if}
{/snippet}

<!-- Starting is also the yes to these commands. -->
{#snippet runs()}
  {#if plan.tests?.length}<p class="muted">{t("plan.runs", { run: plan.tests.join(", ") })}</p>{/if}
{/snippet}

{#snippet notes()}
  <Notes notes={plan.context ?? []} draft={d} {busy} {talk} onTalk={talkIn} onAdd={(text, files, send) => act(() => onNote(text, files, send))} onSend={(id) => act(() => onNoteSend(id))} onRemove={onNoteRemove} onPick={onPickFiles} {onImage} />
{/snippet}

{#snippet leadLine()}
  {#if leadStuck || !leadOpen || silent}
    <p class:warn={leadStuck}>{leadStuck ? t("plan.leadAsks") : !leadOpen ? t("plan.leadClosed") : t("plan.inTerminal")}</p>
  {/if}
  <div class="acts"><button type="button" class="btn" class:primary={leadStuck || !leadOpen || silent} onclick={() => onOpen(plan.lead)}>{t("plan.openTerminal")}</button></div>
{/snippet}

<div class="plan-screen" bind:this={root} onfocusin={(e) => (e.target as HTMLElement).matches?.("[data-say]") && (last = e.target as HTMLInputElement)}>
  {#if big && plan.phase !== "talking"}
    <!-- The map: tasks from left to right, in the order they can happen. -->
    <div class="main" bind:this={main}>
      {#if pending.length}
        <form class="form ask" onsubmit={sendAnswers}>
          <h1>{pending.length === 1 ? t("plan.question1") : t("plan.questions", { n: pending.length })}</h1>
          <Questions questions={pending} draft={d} />
          <div class="acts"><button type="submit" class="btn primary" disabled={!answered || busy}>{t("plan.answer")}</button></div>
        </form>
      {/if}
      <div class="map" style="width:{mapW}px;height:{mapH}px">
        <svg width={mapW} height={mapH} aria-hidden="true">
          {#each shown as s (s.task.key)}
            {#each s.task.after.length ? s.task.after : [""] as a (a)}
              {@const from = a ? places[a] : { x: 0, y: 0 }}
              {#if from}<path d={line(from, places[s.task.key])} class:off={s.change === "out"} />{/if}
            {/each}
          {/each}
        </svg>
        <div class="goal" style="width:{NODE.w}px;height:{NODE.h}px"><h1>{plan.title}</h1></div>
        {#each shown as s (s.task.key)}
          {@const st = standing(s.task, s.change)}
          <button
            type="button"
            class="node"
            class:on={picked === s.task.key}
            class:off={s.change === "out"}
            aria-pressed={picked === s.task.key}
            style="left:{places[s.task.key].x}px;top:{places[s.task.key].y}px;width:{NODE.w}px;height:{NODE.h}px"
            onclick={() => {
              picked = picked === s.task.key ? "" : s.task.key;
              preview = null;
              if (picked) onShowSide();
            }}
          >
            <span class="name">{s.task.title || t("plan.untitled")}</span>
            <span class="sub" class:warn={st.warn}>{st.text}</span>
          </button>
        {/each}
      </div>
      {#if ready}<button type="button" class="btn ghost add" onclick={add}>+ {t("plan.addTask")}</button>{/if}
      {#if preview}
        <section class="preview" aria-label={t("plan.preview")}>
          {#if preview.up}
            <iframe src={`http://localhost:${preview.port}`} title={t("plan.preview")}></iframe>
          {:else}
            <p class="muted">{preview.up === null ? t("plan.looking") : t("plan.nothingAt", { port: preview.port })}</p>
          {/if}
        </section>
      {/if}
    </div>
    <Side label={t("plan.details")} {closed}>
      {#if findingOpen && finding}
        <form class="part" onsubmit={sendFinding}>
          <h1>{t("plan.found")}</h1>
          <p>{finding.found}</p>
          <Questions questions={[finding.question]} draft={d} />
          <label class="row"><input type="checkbox" bind:checked={d.keep} /><span class="text">{t("plan.keep")}</span></label>
          <div class="acts">
            <button type="submit" class="btn primary" disabled={busy || !said(finding.question)}>{t("plan.answer")}</button>
            <Talk {talk} onTalk={talkIn} />
          </div>
        </form>
      {:else if plan.proposal}
        <div class="part">
          <h1>{t("plan.proposal")}</h1>
          <p>{t("plan.proposalNote")}</p>
          <div class="acts">
            <button type="button" class="btn primary" disabled={busy} onclick={() => act(() => onChange(true))}>{t("plan.apply")}</button>
            <button type="button" class="btn ghost" disabled={busy} onclick={() => act(() => onChange(false))}>{t("plan.leave")}</button>
          </div>
        </div>
      {:else if finding}
        <p>{t("plan.weighing")}</p>
        {@render leadLine()}
      {/if}

      {#if ready && !current}
        <div class="part">
          <h1>{agentsNow === 1 ? t("plan.count1") : t("plan.count", { n: agentsNow })}</h1>
          <ul class="facts">
            {#each d.tasks as x (x.key)}<li>{x.title || t("plan.untitled")}<div class="muted">{x.after.length ? t("plan.afterLanding", { list: x.after.map(titleOf).join(", "), base }) : t("plan.startsNow")}</div></li>{/each}
          </ul>
          {@render runs()}
          <div class="acts"><button type="button" class="btn primary" disabled={busy || !titled} onclick={startBig}>{t("raias.start")}</button></div>
        </div>
      {:else if current && ready}
        {@const x = d.tasks.find((k) => k.key === picked)}
        {#if x}
          <div class="part"><label for="pt-title"><h2>{t("plan.task")}</h2></label><input id="pt-title" class="box" data-say bind:value={x.title} /></div>
          <div class="part"><label for="pt-what"><h2>{t("plan.what")}</h2></label><textarea id="pt-what" class="box" rows="5" data-say bind:value={x.what}></textarea></div>
          <div class="part"><label for="pt-proofs"><h2>{t("plan.proofsEach")}</h2></label><textarea id="pt-proofs" class="box" rows="4" data-say value={x.proofs.join("\n")} oninput={(e) => (x.proofs = e.currentTarget.value.split("\n"))} onblur={() => (x.proofs = lines(x.proofs.join("\n")))}></textarea></div>
          <div class="part">
            <label for="pt-agent"><h2>{t("start.agent")}</h2></label>
            <select id="pt-agent" class="box" bind:value={x.agent}>{#each Object.keys(agentLabel).filter((a) => a !== "shell") as a (a)}<option value={a}>{agentLabel[a as Agent]}</option>{/each}</select>
          </div>
          <div class="acts">
            <button type="button" class="btn" onclick={() => (picked = "")}>{t("plan.back")}</button>
            <button type="button" class="btn ghost" disabled={d.tasks.length === 1} onclick={() => ((d.tasks = without(d.tasks, x.key)), (picked = ""))}>{t("plan.remove")}</button>
          </div>
        {/if}
      {:else if current}
        {@const x = current.task}
        {@const c = card(x)}
        <div class="part">
          <h1>{x.title}</h1>
          {#if x.what}<p class="pre">{x.what}</p>{/if}
          {#if holding(x).length && !x.landed}<p class="muted">{t("plan.afterLanding", { list: holding(x).map(titleOf).join(", "), base })}</p>{/if}
        </div>
        {#if x.report}<section><h2>{t("plan.delivery")}</h2><Conversation talk={[{ user: false, text: x.report }]} /></section>{/if}
        {#if x.proofs.length}<section><h2>{t("plan.proofs")}</h2><ul class="facts">{#each x.proofs as p (p)}<li>{p}</li>{/each}</ul></section>{/if}
        {#if c}
          <div class="acts">
            {#if c.draft}
              <button type="button" class="btn" onclick={() => onStartTask(c.id)}>{t("raias.start")}</button>
            {:else}
              <button type="button" class="btn" onclick={() => onOpen(c.id)}>{t("plan.openTerminal")}</button>
              <button type="button" class="btn ghost" aria-pressed={!!preview} onclick={() => (preview ? (preview = null) : look(c.port))}>{t("plan.preview")}</button>
            {/if}
          </div>
        {/if}
      {:else if !finding && !plan.proposal}
        {@render answersList()}
      {/if}

      {#if !current}{@render earlier(plan.talk, spoke(plan))}{/if}
      {#if !findingOpen && !plan.proposal && !current}
        {@render sayForm(t("plan.changeIt"), t("plan.send"))}
        {#if leadStuck || told}{@render leadLine()}{/if}
      {/if}
      {#if !current}{@render notes()}{/if}
    </Side>
  {:else}
    <div class="main" bind:this={main}>
      {#if since && !findingOpen}
        <!-- Rasante, delivered: what the agent says it did, and what to do next. -->
        <div class="form now">
          <h1>{plan.title}</h1>
          <details>
            <summary>{t("plan.agreed")}</summary>
            <div class="agreed"><p class="pre">{plan.change}</p><ul class="facts">{#each plan.proofs as p (p)}<li>{p}</li>{/each}</ul></div>
          </details>
          {@render earlier(talkBefore, false)}
          <Conversation talk={talkNow} />
          {#if spoke(plan)}
            {#if leadStuck}{@render leadLine()}{/if}
            <div class="acts"><button type="button" class="btn primary" onclick={() => onChanges(plan.lead)}>{t("plan.seeChanges")}</button></div>
            {@render goOn()}
          {:else}
            {#if !leadStuck && leadOpen && !silent}<p class="muted" role="status">{t("plan.replying")}</p>{/if}
            {@render leadLine()}
          {/if}
        </div>
      {:else if !big && plan.phase !== "talking"}
        <!-- Rasante: what changes and how it is proved, agreed on one page. -->
        <form class="form" onsubmit={startSmall}>
          <h1>{plan.title}</h1>
          <section><h2>{t("plan.will")}</h2><p class="pre">{plan.change}</p></section>
          {#if plan.phase === "ready"}
            <fieldset class="proofs">
              <legend><h2>{t("plan.proofs")}</h2></legend>
              {#each plan.proofs as p (p)}
                <label class="row"><input type="checkbox" checked={!d.drop[p]} onchange={(e) => (d.drop[p] = !e.currentTarget.checked)} /><span class="text">{p}</span></label>
              {/each}
              <label class="row"><input type="checkbox" aria-label={t("plan.ownProof")} checked={!!d.proof.trim()} onclick={(e) => { e.preventDefault(); if (d.proof.trim()) d.proof = ""; }} /><input class="own" type="text" data-say aria-label={t("plan.ownProof")} placeholder={t("plan.ownProof")} bind:value={d.proof} /></label>
            </fieldset>
            {#if pending.length}<Questions questions={pending} draft={d} />{/if}
            {@render runs()}
            <div class="acts">
              <button type="submit" class="btn primary" disabled={busy || !proofs.length || !answered}>{t("raias.start")}</button>
              <Talk {talk} onTalk={talkIn} />
            </div>
          {:else}
            <section><h2>{t("plan.proofs")}</h2><ul class="facts">{#each plan.proofs as p (p)}<li>{p}</li>{/each}</ul></section>
            {#if findingOpen && finding}
              <section><h2>{t("plan.found")}</h2><p>{finding.found}</p></section>
              <Questions questions={[finding.question]} draft={d} />
              <div class="acts"><button type="button" class="btn primary" disabled={busy || !said(finding.question)} onclick={sendFinding as never}>{t("plan.answer")}</button></div>
            {/if}
            {#if !findingOpen}
              {#if !leadStuck && leadOpen && !silent}<p class="muted" role="status">{t("plan.working")}</p>{/if}
              {@render leadLine()}
            {:else}
              <div class="acts"><button type="button" class="btn" onclick={() => onOpen(plan.lead)}>{t("plan.openTerminal")}</button></div>
            {/if}
          {/if}
        </form>
        {#if plan.talk?.length}
          <div class="form after">
            {@render earlier(plan.talk, spoke(plan) && plan.phase === "ready")}
            {#if spoke(plan) && plan.phase === "ready"}{@render goOn()}{/if}
          </div>
        {/if}
      {:else if pending.length}
        <form class="form" onsubmit={sendAnswers}>
          <h1>{pending.length === 1 ? t("plan.question1") : t("plan.questions", { n: pending.length })}</h1>
          <Questions questions={pending} draft={d} />
          <div class="acts">
            <button type="submit" class="btn primary" disabled={!answered || busy}>{t("plan.answer")}</button>
            <Talk {talk} onTalk={talkIn} />
          </div>
        </form>
      {:else}
        <div class="form now">
          <h1>{plan.title}</h1>
          {#if plan.ask.trim() !== plan.title}<p class="pre">{plan.ask}</p>{/if}
          {#if plan.talk?.length}<Conversation talk={plan.talk} />{/if}
          {#if spoke(plan)}
            {#if leadStuck}{@render leadLine()}{/if}
            {@render goOn()}
          {:else}
            {#if !leadStuck && leadOpen && !silent}<p class="muted" role="status">{plan.talk?.length ? t("plan.replying") : decided.length ? t("plan.thinking") : t("plan.reading")}</p>{/if}
            {@render leadLine()}
          {/if}
        </div>
      {/if}
    </div>
    <Side label={t("plan.sofar")} {closed}>
      {@render notes()}
      {@render facts(t("plan.known"), plan.known)}
      {@render facts(t("plan.assumed"), plan.assumed)}
      {@render facts(t("plan.open"), plan.open)}
      {@render facts(t("plan.out"), plan.out)}
      {@render answersList()}
    </Side>
  {/if}
</div>

<style>
  details {
    min-width: 0;
  }
  summary {
    width: fit-content;
    color: var(--muted);
    cursor: pointer;
  }
  summary:hover {
    color: var(--text);
  }
  details[open] > summary {
    margin-bottom: 12px;
  }
  .agreed {
    display: flex;
    flex-direction: column;
    gap: 10px;
  }
  .after {
    margin-top: 28px;
  }
  .pre {
    white-space: pre-wrap;
  }
  .proofs {
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  .proofs legend {
    padding: 0;
  }
  .ask {
    margin-bottom: 28px;
  }
  .map {
    position: relative;
  }
  .map svg {
    position: absolute;
    inset: 0;
  }
  .map path {
    fill: none;
    stroke: #4a525f;
    stroke-width: 1.5;
  }
  .map path.off {
    opacity: 0.3;
  }
  .goal {
    position: absolute;
    left: 0;
    top: 0;
    display: flex;
    align-items: center;
    padding-right: 12px;
    box-sizing: border-box;
  }
  .goal h1 {
    font-size: 15px;
    display: -webkit-box;
    -webkit-line-clamp: 5;
    line-clamp: 5;
    -webkit-box-orient: vertical;
    overflow: hidden;
  }
  .node {
    position: absolute;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    gap: 6px;
    padding: 12px;
    border: 1px solid var(--line-2);
    border-radius: 9px;
    background: var(--raised);
    color: var(--text);
    font: inherit;
    text-align: left;
    cursor: pointer;
  }
  .node:hover {
    border-color: #4a5260;
  }
  .node.on {
    border-color: var(--mint);
  }
  .node.off .name {
    text-decoration: line-through;
    color: var(--muted);
  }
  .name {
    font-weight: 600;
    line-height: 1.35;
    display: -webkit-box;
    -webkit-line-clamp: 3;
    line-clamp: 3;
    -webkit-box-orient: vertical;
    overflow: hidden;
    overflow-wrap: anywhere;
  }
  .sub {
    margin-top: auto;
    color: var(--muted);
    font-size: 12px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }
  .sub.warn {
    color: var(--amber);
  }
  .add {
    margin-top: 24px;
  }
  .preview {
    margin-top: 24px;
  }
  .preview iframe {
    width: 100%;
    height: 480px;
    border: 1px solid var(--line-2);
    border-radius: 9px;
    background: #fff;
  }
</style>
