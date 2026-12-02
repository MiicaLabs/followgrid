import { getCurrentWindow } from "@tauri-apps/api/window";
import { createSignal, onSettled } from "solid-js";
import { parseNoteKind, type NoteKind } from "@followgrid/editor-core/note-kind";
import type { AudioSourceDto, Event, Warning } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { defaultMeetingTitle } from "../format";
import { dispatch, dispatchExpecting, errorMessage } from "../ipc";
import { PopoverView } from "../components/PopoverView";
import "./popover.css";

const capitalized = (word: string) => word.charAt(0).toUpperCase() + word.slice(1);

const toPercent = (peak: number) => Math.round(Math.min(1, Math.max(0, peak)) * 100);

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
  const [levels, setLevels] = createSignal<Record<AudioSourceDto, number>>({ mic: 0, system: 0 });
  const [note, setNote] = createSignal("");
  const [status, setStatus] = createSignal("Ready");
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
    window.addEventListener("keydown", hideOnEscape);
    window.addEventListener("keydown", markOnShortcut);
    window.addEventListener("keydown", pauseOnShortcut);
    return () => {
      window.removeEventListener("keydown", hideOnEscape);
      window.removeEventListener("keydown", markOnShortcut);
      window.removeEventListener("keydown", pauseOnShortcut);
    };
  });

  const onEvent = (event: Event) => {
    switch (event.type) {
      case "audio_level":
        setLevels((current) => ({ ...current, [event.source]: toPercent(event.peak) }));
        break;
      case "meeting_started":
        setMeetingId(event.meeting_id);
        setPaused(false);
        setStatus("Recording");
        break;
      case "meeting_paused":
        setPaused(event.paused);
        setStatus(event.paused ? "Paused" : "Recording");
        break;
      case "meeting_stopped":
        setMeetingId(null);
        setPaused(false);
        setLevels({ mic: 0, system: 0 });
        setStatus("Meeting saved");
        setWarning(null);
        break;
      case "warning":
        setWarning({ code: event.code, message: event.message });
        break;
      default:
        break;
    }
  };
  useDaemonEvents(onEvent);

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
      setMeetingId(reply.data.id);
      setStatus("Recording");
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
      setStatus(chosen ? `${capitalized(chosen)} noted` : "Marker added");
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
      setStatus(chosen ? `${capitalized(chosen)} noted` : "Note saved");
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
      levels={levels()}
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
