import { createSignal, onSettled } from "solid-js";

/**
 * The recorded time of the call, pauses left out. Timers slow down in a hidden window, so the time comes
 * from the clock, not from ticks.
 */
export function createRecordingClock() {
  const [elapsedMs, setElapsedMs] = createSignal(0);
  let banked = 0;
  let since: number | null = null;
  const recorded = () => banked + (since === null ? 0 : Date.now() - since);
  const set = (ms: number, running: boolean) => {
    banked = ms;
    since = running ? Date.now() : null;
    setElapsedMs(ms);
  };
  onSettled(() => {
    const timer = window.setInterval(() => setElapsedMs(recorded()), 1000);
    return () => window.clearInterval(timer);
  });
  return { elapsedMs, recorded, set };
}
