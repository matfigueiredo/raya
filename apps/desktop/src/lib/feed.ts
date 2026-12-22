import type { Terminal } from "@xterm/xterm";

/** Output handed to xterm.js at a time, and how much is shown before Rust is told. */
const STEP = 128 * 1024;

/**
 * Hands a terminal's output to xterm.js, and says how much of it was shown (`shown`): Rust stops
 * reading a terminal the window is too far behind on.
 *
 * One step at a time, each started from a message and not from a timer: a webview slows down
 * timers that call each other while its window is hidden (Chromium: once a minute after five
 * minutes), and a program printing a lot in a minimized Raya would stand still with them.
 */
export function feed(term: Terminal, shown: (bytes: number) => void) {
  let queue: Uint8Array[] = [];
  let busy = false;
  let unsaid = 0;
  const turn = new MessageChannel();
  turn.port1.onmessage = next;

  function next() {
    // Before writing, not after: the first output after a key is written at once, and `done`
    // then runs inside `write`.
    busy = queue.length > 0;
    let bytes = 0;
    while (queue.length && bytes < STEP) {
      const data = queue.shift()!;
      bytes += data.length;
      const last = !queue.length || bytes >= STEP;
      term.write(data, last ? () => done(bytes) : undefined);
    }
  }
  function done(bytes: number) {
    unsaid += bytes;
    if (unsaid >= STEP) {
      shown(unsaid);
      unsaid = 0;
    }
    if (queue.length) turn.port2.postMessage(null);
    else busy = false;
  }

  return {
    push(data: Uint8Array) {
      queue.push(data);
      if (!busy) next();
    },
    stop() {
      queue = [];
      turn.port1.close();
    },
  };
}
