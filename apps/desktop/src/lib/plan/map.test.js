import assert from "node:assert/strict";
import { test } from "node:test";
import { compare, layout, without } from "./map";

const t = (key, after = [], more = {}) => ({ key, title: key, what: "", proofs: [], after, agent: null, task_id: null, base: "", landed: false, ...more });

test("a task sits to the right of everything it waits for, never on top of another", () => {
  const at = layout([t("show", ["refuse", "apply"]), t("apply"), t("refuse", ["apply"]), t("sheet"), t("mail", ["apply"])]);
  assert.ok(at.apply.x < at.refuse.x && at.refuse.x < at.show.x);
  assert.equal(at.apply.x, at.sheet.x);
  assert.equal(new Set(Object.values(at).map((p) => `${p.x}:${p.y}`)).size, 5);
});

test("a new task leaves the others where they were", () => {
  const before = [t("a"), t("b", ["a"]), t("c")];
  const [x, y] = [layout(before), layout([...before, t("d", ["a"])])];
  for (const k of ["a", "b", "c"]) assert.deepEqual(x[k], y[k]);
});

test("a proposal says what is new, edited and out", () => {
  const got = compare([t("a"), t("b"), t("c", ["b"])], [t("a"), t("b", [], { title: "outro" }), t("d")]);
  assert.deepEqual(got.map((g) => [g.task.key, g.change]), [["a", null], ["b", "edited"], ["d", "new"], ["c", "out"]]);
});

test("whoever waited for a removed task waits for what it waited for", () => {
  assert.deepEqual(without([t("a"), t("b", ["a"]), t("c", ["b", "a"])], "b").map((x) => [x.key, x.after]), [["a", []], ["c", ["a"]]]);
});
