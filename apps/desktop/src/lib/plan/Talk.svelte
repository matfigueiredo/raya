<script lang="ts" module>
  export interface TalkState {
    phase: "idle" | "offer" | "downloading" | "recording" | "transcribing";
    seconds: number;
    percent: number;
  }
</script>

<script lang="ts">
  // The microphone beside a text field: what is said is written there, never sent.
  import { t } from "../i18n.svelte";
  import { tip } from "../tip";

  let { talk, onTalk, small = false }: { talk: TalkState; onTalk: (button: HTMLElement) => void; /** Only the icon, inside a field. */ small?: boolean } = $props();
</script>

<!-- A mousedown would take the focus from the field the words go to. -->
<button type="button" class="btn voice-btn talk" class:small class:ghost={small} aria-label={small ? (talk.phase === "recording" ? t("voice.stop") : t("voice.talk")) : undefined} class:rec={talk.phase === "recording"} disabled={talk.phase === "transcribing" || talk.phase === "downloading"} aria-pressed={talk.phase === "recording"} use:tip={`${talk.phase === "recording" ? t("voice.stop") : t("ask.talkTip")} · Ctrl+Shift+Space`} onmousedown={(e) => e.preventDefault()} onclick={(e) => onTalk(e.currentTarget)}>
  {#if talk.phase === "recording"}
    <span class="rec-dot" aria-hidden="true"></span>{#if !small}{t("ask.stop")}{/if}<span class="mono">{Math.floor(talk.seconds / 60)}:{String(talk.seconds % 60).padStart(2, "0")}</span>
  {:else if talk.phase === "transcribing"}
    {small ? "…" : t("voice.transcribing")}
  {:else if talk.phase === "downloading"}
    {talk.percent}%
  {:else}
    <svg width="15" height="15" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><rect x="9" y="3" width="6" height="11" rx="3" /><path d="M5 11a7 7 0 0 0 14 0M12 18v3" /></svg>
    {#if !small}{t("voice.talk")}{/if}
  {/if}
</button>

<style>
  .talk {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    gap: 7px;
    /* The widest of its labels fits, so recording does not push the buttons beside it. */
    min-width: 122px;
  }
  .small {
    min-width: 52px;
    padding: 0 6px;
  }
  .rec {
    color: #ffb4b4;
  }
  .rec-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: #ff5d5d;
  }
</style>
