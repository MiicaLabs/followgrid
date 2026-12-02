import { getCurrentWindow } from "@tauri-apps/api/window";
import { createSignal, onSettled } from "solid-js";
import { parseNoteKind, type NoteKind } from "@followgrid/editor-core/note-kind";
import type { AudioSourceDto, Event, Warning } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { defaultMeetingTitle } from "../format";
import { t } from "../i18n";
import { dispatch, dispatchExpecting, errorMessage, getCapture } from "../ipc";
import { PopoverView, type RecentNote } from "../components/PopoverView";
import "./popover.css";

/** Level events kept per source for the waveform, about the width of the popover. */
const HISTORY = 64;

const noHistory = (): Record<AudioSourceDto, number[]> => ({ mic: [], system: [] });

function noteDoc(text: string): string {
  return JSON.stringify({
    type: "doc",
    content: [{ type: "paragraph", content: [{ type: "text", text }] }],
  });
}

export function Popover() {
  const [meetingId, setMeetingId] = createSignal<string | null>(null);
  const [paused, setPaused] = createSignal(false);
  const [kind, setKind] = createSignal<NoteKind | null>(null);
  const [title, setTitle] = createSignal("");
  const [elapsedMs, setElapsedMs] = createSignal(0);
  const [history, setHistory] = createSignal(noHistory());
  const [recent, setRecent] = createSignal<RecentNote[]>([]);
  const [note, setNote] = createSignal("");
  const [status, setStatus] = createSignal(t().popover.ready);
  const [warning, setWarning] = createSignal<Warning | null>(null);

  const capturing = () => meetingId() !== null;

  onSettled(() => {
    const hideOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") void getCurrentWindow().hide();
    };
    const markOnShortcut = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.shiftKey && event.code === "KeyM") {
        event.preventDefault();
        void addMarker();
      }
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
    window.addEventListener("keydown", markOnShortcut);
    window.addEventListener("keydown", pauseOnShortcut);
    const timer = window.setInterval(() => {
      if (capturing() && !paused()) setElapsedMs((ms) => ms + 1000);
    }, 1000);
    return () => {
      window.clearInterval(timer);
      window.removeEventListener("focus", syncOnFocus);
      window.removeEventListener("keydown", hideOnEscape);
      window.removeEventListener("keydown", markOnShortcut);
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
    setRecent([]);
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

  const remember = (kind: NoteKind | null, text: string) =>
    setRecent((current) => [...current.slice(-2), { atMs: elapsedMs(), kind, text }]);

  let captureInFlight = false;
  const toggleCapture = async () => {
    if (captureInFlight) return;
    captureInFlight = true;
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
      captureInFlight = false;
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

  let markerInFlight = false;
  const addMarker = async () => {
    const id = meetingId();
    if (id === null || markerInFlight) return;
    const chosen = kind();
    markerInFlight = true;
    try {
      await dispatch({
        type: "note_upsert",
        meeting_id: id,
        timestamp_ms: null,
        tag: chosen ?? "marker",
        doc_json: chosen ? "{}" : noteDoc("Marker"),
        content_md: chosen ? "" : "Marker",
      });
      setKind(null);
      remember(chosen, chosen ? "" : t().popover.marker);
      setStatus(chosen ? t().popover.kindNoted(t().kinds[chosen]) : t().popover.markerAdded);
    } catch (error) {
      setStatus(errorMessage(error));
    } finally {
      markerInFlight = false;
    }
  };

  const saveNote = async () => {
    const id = meetingId();
    // A typed /kind wins over the chip; a kind alone is a marker of that kind.
    const typed = parseNoteKind(note().trim());
    const chosen = typed.kind ?? kind();
    const text = typed.text;
    if (id === null || (text === "" && chosen === null)) return;
    try {
      await dispatch({
        type: "note_upsert",
        meeting_id: id,
        timestamp_ms: null,
        tag: chosen,
        doc_json: text === "" ? "{}" : noteDoc(text),
        content_md: text,
      });
      setNote("");
      setKind(null);
      remember(chosen, text);
      setStatus(chosen ? t().popover.kindNoted(t().kinds[chosen]) : t().popover.noteSaved);
    } catch (error) {
      setStatus(errorMessage(error));
    }
  };

  return (
    <PopoverView
      capturing={capturing()}
      paused={paused()}
      kind={kind()}
      onKind={setKind}
      title={title()}
      elapsedMs={elapsedMs()}
      history={history()}
      recent={recent()}
      note={note()}
      status={status()}
      warning={warning()}
      onToggleCapture={toggleCapture}
      onTogglePause={togglePause}
      onAddMarker={addMarker}
      onNote={setNote}
      onSaveNote={saveNote}
    />
  );
}
