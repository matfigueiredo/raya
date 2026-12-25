import type { Plan, PlanTask } from "../api";

export const NODE = { w: 196, h: 112, gapX: 44, gapY: 24 };

export interface Place {
  x: number;
  y: number;
}

/** Where each task goes on the map: a column further than the last task it waits for, and as
 *  close as possible to the row of the first. The goal takes the first column. Two tasks never
 *  share a place, and adding a task leaves the ones before it where they were. */
export function layout(tasks: Pick<PlanTask, "key" | "after">[]): Record<string, Place> {
  const byKey = new Map(tasks.map((t) => [t.key, t]));
  const depth = new Map<string, number>();
  const deep = (key: string, seen: Set<string>): number => {
    if (depth.has(key)) return depth.get(key)!;
    const t = byKey.get(key);
    if (!t || seen.has(key)) return 0;
    const d = 1 + Math.max(0, ...t.after.map((a) => deep(a, new Set([...seen, key]))));
    depth.set(key, d);
    return d;
  };
  tasks.forEach((t) => deep(t.key, new Set()));
  const row = new Map<string, number>();
  const taken = new Set<string>();
  for (const t of [...tasks].sort((a, b) => depth.get(a.key)! - depth.get(b.key)!)) {
    const col = depth.get(t.key)!;
    const from = t.after.map((a) => row.get(a)).filter((r) => r !== undefined);
    let r = from.length ? Math.min(...from) : 0;
    while (taken.has(`${col}:${r}`)) r++;
    taken.add(`${col}:${r}`);
    row.set(t.key, r);
  }
  return Object.fromEntries(tasks.map((t) => [t.key, { x: depth.get(t.key)! * (NODE.w + NODE.gapX), y: row.get(t.key)! * (NODE.h + NODE.gapY) }]));
}

/** The line from the right side of one box to the left side of another. */
export function line(a: Place, b: Place): string {
  const [x1, y1, x2, y2] = [a.x + NODE.w, a.y + NODE.h / 2, b.x, b.y + NODE.h / 2];
  const mid = x2 - NODE.gapX / 2;
  return `M ${x1} ${y1} H ${mid} V ${y2} H ${x2}`;
}

export type Change = "new" | "edited" | "out" | null;

/** A running plan beside the list proposed for it: every task of both, and what happens to each. */
export function compare(now: PlanTask[], next: PlanTask[]): { task: PlanTask; change: Change }[] {
  const same = (a: PlanTask, b: PlanTask) => a.title === b.title && a.what === b.what && a.proofs.join("\n") === b.proofs.join("\n") && [...a.after].sort().join() === [...b.after].sort().join();
  const out = next.map((task) => {
    const old = now.find((o) => o.key === task.key);
    return { task, change: (!old ? "new" : same(old, task) ? null : "edited") as Change };
  });
  for (const old of now) if (!next.some((t) => t.key === old.key)) out.push({ task: { ...old, after: old.after.filter((a) => next.some((t) => t.key === a)) }, change: "out" });
  return out;
}

/** Takes a task out: whoever waited for it waits for what it waited for. */
export function without(tasks: PlanTask[], key: string): PlanTask[] {
  const gone = tasks.find((t) => t.key === key);
  if (!gone) return tasks;
  return tasks.filter((t) => t.key !== key).map((t) => (t.after.includes(key) ? { ...t, after: [...new Set([...t.after.filter((a) => a !== key), ...gone.after])] } : t));
}

/** The user has something to decide in this plan. */
export const waitsUser = (p: Plan): boolean =>
  p.phase === "ready" || !!p.proposal || p.questions.some((q) => q.answer === null) || (!!p.finding && p.finding.question.answer === null);

/** The agent spoke last: an answer, or what it delivered. */
export const spoke = (p: Plan): boolean => !!p.talk?.length && !p.talk[p.talk.length - 1].user;

/** Rasante, started: the agent finished and said what it did. */
export const delivered = (p: Plan): boolean => p.skill === "rasante" && p.phase === "running" && spoke(p) && p.talk.length > p.before;

/** The right column holds the next step (start, a finding, a new list): it stays open. */
export const sideNeeded = (p: Plan): boolean =>
  p.skill === "mergulho" && (p.phase === "ready" || !!p.proposal || (!!p.finding && p.finding.question.answer === null));
