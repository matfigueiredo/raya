import type { Plan } from "../api";
import { t } from "../i18n.svelte";
import { delivered, spoke } from "./map";
import { news } from "./drafts.svelte";

/** A plan in one line, for its card: what it asks of the user, or how far it got. Null while
 *  its agent's own status says it all. `resting`: that agent is not working now. */
export function brief(p: Plan, base: string, resting: boolean): { text: string; warn: boolean } | null {
  const asked = p.questions.filter((q) => q.answer === null).length + (p.finding && p.finding.question.answer === null ? 1 : 0);
  if (asked && p.phase !== "ready") return { text: asked === 1 ? t("plan.question1") : t("plan.questions", { n: asked }), warn: true };
  if (p.proposal) return { text: t("plan.proposal"), warn: true };
  if (p.phase === "ready") return { text: t("plan.toCheck"), warn: true };
  if (resting && p.phase === "talking" && spoke(p)) return { text: t("plan.answered"), warn: news(p) };
  if (resting && delivered(p)) return { text: t("plan.delivered"), warn: news(p) };
  if (p.phase === "running" && p.skill === "mergulho") return { text: t("plan.nLanded", { k: p.tasks.filter((x) => x.landed).length, n: p.tasks.length, base }), warn: false };
  return null;
}
