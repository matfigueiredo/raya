// One shared clock for "12 min here" on the lane cards. It ticks once a minute, only while a
// board is on screen and the window is visible, so an idle Raya does no work for it.
export const clock = $state({ now: Date.now() });

let users = 0;
let timer: ReturnType<typeof setTimeout> | undefined;

function schedule() {
  clearTimeout(timer);
  if (!users || document.hidden) return;
  clock.now = Date.now();
  // Wake at the next whole minute, then every minute.
  timer = setTimeout(schedule, 60_000 - (clock.now % 60_000) + 50);
}

const onVisibility = () => schedule();

/** Call when a board mounts; returns the cleanup for when it unmounts. */
export function useClock(): () => void {
  if (users++ === 0) document.addEventListener("visibilitychange", onVisibility);
  schedule();
  return () => {
    if (--users === 0) {
      clearTimeout(timer);
      document.removeEventListener("visibilitychange", onVisibility);
    }
  };
}

/** "agora", "12 min", "3 h", "2 d" from a time in seconds. */
export function since(seconds: number, now: number): { n: number; unit: "now" | "min" | "h" | "d" } {
  const mins = Math.max(0, Math.floor((now / 1000 - seconds) / 60));
  if (mins < 1) return { n: 0, unit: "now" };
  if (mins < 60) return { n: mins, unit: "min" };
  if (mins < 60 * 24) return { n: Math.floor(mins / 60), unit: "h" };
  return { n: Math.floor(mins / 1440), unit: "d" };
}
