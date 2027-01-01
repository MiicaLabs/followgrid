import { getCurrentWindow } from "@tauri-apps/api/window";
import { createSignal, onSettled } from "solid-js";
import type { AudioSourceDto, Event, Warning } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { defaultMeetingTitle } from "../format";
import { t } from "../i18n";
import { dispatch, dispatchExpecting, errorMessage, getCapture, subscribeShortcut } from "../ipc";
import { PopoverView } from "../components/PopoverView";
import "./popover.css";

/** Level events kept per source for the waveform, about the width of the popover. */
const HISTORY = 64;

const noHistory = (): Record<AudioSourceDto, number[]> => ({ mic: [], system: [] });

export function Popover() {
  const [meetingId, setMeetingId] = createSignal<string | null>(null);
  const [paused, setPaused] = createSignal(false);
  const [title, setTitle] = createSignal("");
  const [elapsedMs, setElapsedMs] = createSignal(0);
  const [history, setHistory] = createSignal(noHistory());
  const [status, setStatus] = createSignal(t().popover.ready);
  const [warning, setWarning] = createSignal<Warning | null>(null);

  const capturing = () => meetingId() !== null;

  onSettled(() => {
    const hideOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") void getCurrentWindow().hide();
    };
    const pauseOnShortcut = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.shiftKey && event.code === "KeyP" && !event.repeat) {
        event.preventDefault();
        void togglePause();
      }
    };
    void sync();
    const syncOnFocus = () => void sync();
    window.addEventListener("focus", syncOnFocus);
    window.addEventListener("keydown", hideOnEscape);
    window.addEventListener("keydown", pauseOnShortcut);
    // The global shortcut starts or stops the capture even while the popover is hidden.
    let stopShortcut: (() => void) | undefined;
    let closed = false;
    void subscribeShortcut(() => void toggleCapture()).then((unlisten) => {
      if (closed) unlisten();
      else stopShortcut = unlisten;
    });
    const timer = window.setInterval(() => {
      if (capturing() && !paused()) setElapsedMs((ms) => ms + 1000);
    }, 1000);
    return () => {
      closed = true;
      stopShortcut?.();
      window.clearInterval(timer);
      window.removeEventListener("focus", syncOnFocus);
      window.removeEventListener("keydown", hideOnEscape);
      window.removeEventListener("keydown", pauseOnShortcut);
    };
  });

  const onEvent = (event: Event) => {
    switch (event.type) {
      case "audio_level":
        setHistory((current) => ({
          ...current,
          [event.source]: [...current[event.source].slice(1 - HISTORY), Math.max(0, event.peak)],
        }));
        break;
      case "meeting_started":
        begin(event.meeting_id, event.title);
        break;
      case "meeting_paused":
        setPaused(event.paused);
        setStatus(event.paused ? t().popover.paused : t().popover.recording);
        break;
      case "meeting_stopped":
        end(t().popover.meetingSaved);
        break;
      case "warning":
        setWarning({ code: event.code, message: event.message });
        break;
      default:
        break;
    }
  };
  useDaemonEvents(onEvent);

  // The start reply and the start event both land here; the event also covers a start from the main window.
  function begin(id: string, meetingTitle: string) {
    if (meetingId() === id) return;
    setMeetingId(id);
    setTitle(meetingTitle);
    setPaused(false);
    setElapsedMs(0);
    setStatus(t().popover.recording);
  }

  function end(message: string) {
    setMeetingId(null);
    setPaused(false);
    setHistory(noHistory());
    setStatus(message);
    setWarning(null);
  }

  // Events only tell what happens while the page is loaded; a reloaded popover asks the daemon.
  async function sync() {
    try {
      const capture = await getCapture();
      if (capture === null) {
        if (capturing()) end(t().popover.ready);
        return;
      }
      begin(capture.meeting.id, capture.meeting.title);
      setPaused(capture.paused);
      setElapsedMs(capture.elapsed_ms);
      setStatus(capture.paused ? t().popover.paused : t().popover.recording);
    } catch (error) {
      setStatus(errorMessage(error));
    }
  }

  // Stopping flushes and saves the recording before the daemon answers: the buttons wait with it.
  const [captureInFlight, setCaptureInFlight] = createSignal(false);
  const toggleCapture = async () => {
    if (captureInFlight()) return;
    setCaptureInFlight(true);
    try {
      if (capturing()) {
        await dispatch({ type: "meeting_stop" });
        return;
      }
      const reply = await dispatchExpecting(
        { type: "meeting_start", title: defaultMeetingTitle() },
        "meeting",
      );
      begin(reply.data.id, reply.data.title);
    } catch (error) {
      setStatus(errorMessage(error));
    } finally {
      setCaptureInFlight(false);
    }
  };

  let pauseInFlight = false;
  const togglePause = async () => {
    if (meetingId() === null || pauseInFlight) return;
    pauseInFlight = true;
    try {
      await dispatch({ type: "meeting_pause" });
    } catch (error) {
      setStatus(errorMessage(error));
    } finally {
      pauseInFlight = false;
    }
  };

  return (
    <PopoverView
      capturing={capturing()}
      paused={paused()}
      title={title()}
      elapsedMs={elapsedMs()}
      history={history()}
      status={status()}
      warning={warning()}
      busy={captureInFlight()}
      onToggleCapture={toggleCapture}
      onTogglePause={togglePause}
    />
  );
}
