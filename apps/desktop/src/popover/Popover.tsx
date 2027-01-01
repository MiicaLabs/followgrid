import { getCurrentWindow } from "@tauri-apps/api/window";
import { createSignal, onSettled } from "solid-js";
import type { Event, Warning } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { defaultMeetingTitle } from "../format";
import {
  dispatch,
  dispatchExpecting,
  errorMessage,
  fitPopover,
  getCapture,
  openMain,
  type PopoverTarget,
  subscribeShortcut,
} from "../ipc";
import { PopoverView, type PopoverViewProps } from "../components/PopoverView";
import "./popover.css";

export function Popover() {
  const [capture, setCapture] = createSignal<{ id: string; title: string; paused: boolean } | null>(null);
  const [elapsedMs, setElapsedMs] = createSignal(0);
  const [saved, setSaved] = createSignal<PopoverViewProps["saved"]>(null);
  const [failure, setFailure] = createSignal<PopoverViewProps["failure"]>(null);
  const [warning, setWarning] = createSignal<Warning | null>(null);

  // Timers slow down in a hidden window, so the recorded time comes from the clock, not from ticks.
  let banked = 0;
  let since: number | null = null;
  const recorded = () => banked + (since === null ? 0 : Date.now() - since);
  const setClock = (ms: number, running: boolean) => {
    banked = ms;
    since = running ? Date.now() : null;
    setElapsedMs(ms);
  };

  const fail = (kind: "start" | "daemon" | "command", error: unknown) =>
    setFailure({ kind, message: errorMessage(error) });

  onSettled(() => {
    const onKey = (event: KeyboardEvent) => {
      const command = event.metaKey || event.ctrlKey;
      if (event.key === "Escape") void getCurrentWindow().hide();
      if (command && event.key === ",") {
        event.preventDefault();
        open({ view: "settings" });
      }
      if (command && event.shiftKey && event.code === "KeyP" && !event.repeat) {
        event.preventDefault();
        void togglePause();
      }
    };
    void sync();
    const syncOnFocus = () => void sync();
    window.addEventListener("focus", syncOnFocus);
    window.addEventListener("keydown", onKey);
    // The global shortcut starts or stops the capture even while the popover is hidden.
    let stopShortcut: (() => void) | undefined;
    let closed = false;
    void subscribeShortcut(() => void (capture() ? stop() : start())).then((unlisten) => {
      if (closed) unlisten();
      else stopShortcut = unlisten;
    });
    const timer = window.setInterval(() => setElapsedMs(recorded()), 1000);

    // The window takes the height of the view. A hidden window runs no resize observer, but
    // mutations still arrive and reading the height still lays the page out.
    const root = document.getElementById("root")!;
    let fitted = 0;
    const fit = () => {
      const view = root.firstElementChild as HTMLElement | null;
      if (!view) return;
      const height = view.offsetHeight + root.offsetHeight - root.clientHeight;
      if (height === fitted) return;
      fitted = height;
      fitPopover(height).catch((error) => console.error(error));
    };
    const observer = new MutationObserver(fit);
    observer.observe(root, { subtree: true, childList: true, characterData: true, attributes: true });
    void document.fonts.ready.then(fit);
    fit();

    return () => {
      closed = true;
      stopShortcut?.();
      observer.disconnect();
      window.clearInterval(timer);
      window.removeEventListener("focus", syncOnFocus);
      window.removeEventListener("keydown", onKey);
    };
  });

  const onEvent = (event: Event) => {
    switch (event.type) {
      case "meeting_started":
        begin(event.meeting_id, event.title);
        break;
      case "meeting_paused": {
        const current = capture();
        if (current) setCapture({ ...current, paused: event.paused });
        setClock(recorded(), !event.paused);
        break;
      }
      case "meeting_stopped": {
        const current = capture();
        if (current) setSaved({ meetingId: current.id, title: current.title, durationMs: recorded() });
        end();
        break;
      }
      case "warning":
        setWarning(event.code === "capture_source_restored" ? null : { code: event.code, message: event.message });
        break;
      default:
        break;
    }
  };
  useDaemonEvents(onEvent);

  // The start reply and the start event both land here; the event also covers a start from the main window.
  function begin(id: string, title: string) {
    if (capture()?.id === id) return;
    setCapture({ id, title, paused: false });
    setSaved(null);
    setFailure(null);
    setClock(0, true);
  }

  function end() {
    setCapture(null);
    setFailure(null);
    setWarning(null);
    setClock(0, false);
  }

  // Events only tell what happens while the page is loaded; a reloaded popover asks the daemon.
  async function sync() {
    try {
      const current = await getCapture();
      setFailure((last) => (last?.kind === "daemon" ? null : last));
      if (current === null) {
        if (capture()) end();
        return;
      }
      setCapture({ id: current.meeting.id, title: current.meeting.title, paused: current.paused });
      setSaved(null);
      setClock(current.elapsed_ms, !current.paused);
    } catch (error) {
      fail("daemon", error);
    }
  }

  // Stopping flushes and saves the recording before the daemon answers: the buttons wait with it.
  const [busy, setBusy] = createSignal(false);
  let inFlight = false;
  const alone = async (command: () => Promise<void>) => {
    if (inFlight) return;
    inFlight = true;
    setBusy(true);
    setFailure(null);
    try {
      await command();
    } finally {
      inFlight = false;
      setBusy(false);
    }
  };

  const start = () =>
    alone(async () => {
      try {
        const reply = await dispatchExpecting({ type: "meeting_start", title: defaultMeetingTitle() }, "meeting");
        begin(reply.data.id, reply.data.title);
      } catch (error) {
        fail("start", error);
      }
    });

  const stop = () =>
    alone(async () => {
      try {
        await dispatch({ type: "meeting_stop" });
      } catch (error) {
        fail("command", error);
      }
    });

  let pauseInFlight = false;
  const togglePause = async () => {
    if (capture() === null || pauseInFlight) return;
    pauseInFlight = true;
    setFailure(null);
    try {
      await dispatch({ type: "meeting_pause" });
    } catch (error) {
      fail("command", error);
    } finally {
      pauseInFlight = false;
    }
  };

  const open = (to?: PopoverTarget) => void openMain(to).catch((error) => fail("command", error));

  return (
    <PopoverView
      capture={capture()}
      elapsedMs={elapsedMs()}
      saved={saved()}
      failure={failure()}
      warning={warning()}
      busy={busy()}
      onStart={() => void start()}
      onStop={() => void stop()}
      onTogglePause={() => void togglePause()}
      onRetry={() => void sync()}
      onOpen={open}
    />
  );
}
