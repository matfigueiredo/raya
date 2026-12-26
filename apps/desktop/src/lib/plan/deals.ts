import type { Deal, Deals } from "../api";

/** The ones that count, together with the plan they came from, newest plan first. */
export function byPlan(list: Deal[]): { id: string; title: string; list: Deal[] }[] {
  const out: { id: string; title: string; list: Deal[] }[] = [];
  for (const d of list) {
    if (d.state === "retired") continue;
    const g = out.find((x) => x.id === d.plan_id);
    if (g) g.list.push(d);
    else out.unshift({ id: d.plan_id, title: d.plan, list: [d] });
  }
  return out;
}

const ORDER: Deal["state"][] = ["broken", "look", "changed", "unproven", "unsure"];

/** The one to open first: what needs the user most, else the first on the list. */
export function first(list: Deal[]): Deal | null {
  for (const s of ORDER) {
    const d = list.find((x) => x.state === s);
    if (d) return d;
  }
  return byPlan(list)[0]?.list[0] ?? null;
}

/** Who broke it: the task, or the commit when no task of Raya did. */
export const who = (d: Deal): string => d.broke?.task || d.broke?.subject || "";

/** The board's line about a project: how many count, and the one thing worth saying. Null: the
 *  project has none. */
export function line(all: Deals, projectId: string): { n: number; key: "broken" | "waits" | "checking" | null; k: number } | null {
  const mine = all.list.filter((d) => d.project_id === projectId && d.state !== "retired");
  const asks = all.asks.filter((a) => a.project_id === projectId).length;
  if (!mine.length) return null;
  const broken = mine.filter((d) => d.state === "broken").length;
  const waits = asks + mine.filter((d) => d.state === "look").length;
  const checking = all.checking.includes(projectId);
  const key = broken ? "broken" : waits ? "waits" : checking ? "checking" : null;
  return { n: mine.length, key, k: broken || waits };
}
