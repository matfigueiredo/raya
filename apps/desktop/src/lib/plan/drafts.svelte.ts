import type { Plan, PlanTask } from "../api";

/** What the user is still writing in a plan. Kept while Raya is open, so a look at a terminal
 *  loses nothing. */
export class PlanDraft {
  /** Question id → the option picked (its index), or "own" for the user's own words. */
  pick = $state<Record<string, number | "own">>({});
  own = $state<Record<string, string>>({});
  say = $state("");
  /** A note being written, and the files that go with it. */
  note = $state("");
  files = $state<string[]>([]);
  /** Rasante: which proofs stay, and one of the user's. */
  drop = $state<Record<string, boolean>>({});
  proof = $state("");
  tasks = $state<PlanTask[]>([]);
  /** The tasks as the agent sent them, to notice when it sends others. */
  from = "";
  keep = $state(true);
}

const drafts = new Map<string, PlanDraft>();

export function draftOf(p: Plan): PlanDraft {
  let d = drafts.get(p.id);
  if (!d) drafts.set(p.id, (d = new PlanDraft()));
  return d;
}
