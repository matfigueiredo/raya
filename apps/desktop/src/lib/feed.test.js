import assert from "node:assert/strict";
import { test } from "node:test";
import { Terminal } from "@xterm/xterm";
import { feed } from "./feed";

const bytes = (text) => new TextEncoder().encode(text);
const settle = () => new Promise((done) => setTimeout(done, 50));
const screen = (term) => term.buffer.active.getLine(term.buffer.active.baseY).translateToString(true);

// xterm.js writes the first output after a key at once, inside `write`, and not a moment later.
test("every key typed is shown", async (t) => {
  const term = new Terminal();
  const output = feed(term, () => {});
  t.after(output.stop);
  term.onData((key) => output.push(bytes(key)));
  output.push(bytes("$ "));
  await settle();
  for (const key of "hello") {
    term.input(key);
    await settle();
  }
  assert.equal(screen(term), "$ hello");
});

test("a key typed while a lot is printed does not stop the output", async (t) => {
  const term = new Terminal();
  let shown = 0;
  const output = feed(term, (n) => (shown += n));
  t.after(output.stop);
  const chunk = bytes("0123456789\r\n".repeat(2000));
  term.onData((key) => output.push(bytes(key)));
  for (let i = 0; i < 40; i++) {
    output.push(chunk);
    if (i % 7 === 0) term.input("x");
    if (i % 5 === 0) await settle();
  }
  output.push(bytes("\x1b[2J\x1b[Hend"));
  for (let i = 0; i < 100 && screen(term) !== "end"; i++) await settle();
  assert.equal(screen(term), "end");
  // Less than one step may still be unsaid.
  assert.ok(40 * chunk.length - shown < 128 * 1024, `${shown} shown`);
});
