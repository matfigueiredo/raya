<script lang="ts">
  // Questions with their options, and always a field for the user's own answer.
  import type { Question } from "../api";
  import { t } from "../i18n.svelte";
  import type { PlanDraft } from "./drafts.svelte";

  interface Props {
    questions: Question[];
    draft: PlanDraft;
  }
  let { questions, draft }: Props = $props();
</script>

{#each questions as q (q.id + q.text)}
  <fieldset>
    <legend>{q.text}</legend>
    {#each q.options as o, i (i)}
      <label class="row">
        <input type="radio" name={q.id} checked={draft.pick[q.id] === i} onchange={() => (draft.pick[q.id] = i)} />
        <span class="text">{o.text}</span>
        <span class="note">{[i === q.recommended ? t("plan.recommended") : "", o.note].filter(Boolean).join(". ")}</span>
      </label>
    {/each}
    <label class="row">
      <input type="radio" name={q.id} aria-label={t("plan.own")} checked={draft.pick[q.id] === "own"} onchange={() => (draft.pick[q.id] = "own")} />
      <input
        class="own"
        type="text"
        data-say
        aria-label={`${t("plan.own")}: ${q.text}`}
        placeholder={t("plan.own")}
        bind:value={draft.own[q.id]}
        onfocus={() => (draft.pick[q.id] = "own")}
        oninput={() => (draft.pick[q.id] = "own")}
      />
    </label>
  </fieldset>
{/each}

<style>
  fieldset {
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  fieldset + fieldset {
    padding-top: 18px;
    border-top: 1px solid var(--line);
  }
  legend {
    float: left;
    width: 100%;
    padding: 0;
    margin: 0 0 6px;
    font-size: 15px;
    font-weight: 600;
    line-height: 1.4;
    overflow-wrap: anywhere;
  }
  .row {
    clear: both;
  }
</style>
