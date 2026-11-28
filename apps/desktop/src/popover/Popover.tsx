import { getCurrentWindow } from "@tauri-apps/api/window";
import { createSignal, onSettled } from "solid-js";
import type { AudioSourceDto, Event, Warning } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { dispatch, dispatchExpecting, errorMessage } from "../ipc";
import { PopoverView } from "../components/PopoverView";
import "./popover.css";

const toPercent = (peak: number) => Math.round(Math.min(1, Math.max(0, peak)) * 100);

function noteDoc(text: string): string {
  return JSON.stringify({
    type: "doc",
    content: [{ type: "paragraph", content: [{ type: "text", text }] }],
  });
}

export function Popover() {
  const [meetingId, setMeetingId] = createSignal<string | null>(null);
  const [levels, setLevels] = createSignal<Record<AudioSourceDto, number>>({ mic: 0, system: 0 });
  const [note, setNote] = createSignal("");
  const [status, setStatus] = createSignal("Ready");
  const [warning, setWarning] = createSignal<Warning | null>(null);

  const capturing = () => meetingId() !== null;

  onSettled(() => {
    const hideOnEscape = (event: KeyboardEvent) => {
      if (event.key === "Escape") void getCurrentWindow().hide();
    };
    window.addEventListener("keydown", hideOnEscape);
    return () => window.removeEventListener("keydown", hideOnEscape);
  });

  const onEvent = (event: Event) => {
    switch (event.type) {
      case "audio_level":
        setLevels((current) => ({ ...current, [event.source]: toPercent(event.peak) }));
        break;
      case "meeting_started":
        setMeetingId(event.meeting_id);
        setStatus("Recording");
        break;
      case "meeting_stopped":
        setMeetingId(null);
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

  const toggleCapture = async () => {
    try {
      if (capturing()) {
        await dispatch({ type: "meeting_stop" });
        return;
      }
      const reply = await dispatchExpecting(
        { type: "meeting_start", title: `Meeting ${new Date().toLocaleString()}` },
        "meeting",
      );
      setMeetingId(reply.data.id);
      setStatus("Recording");
    } catch (error) {
      setStatus(errorMessage(error));
    }
  };

  const saveNote = async () => {
    const id = meetingId();
    const text = note().trim();
    if (id === null || text === "") return;
    try {
      await dispatch({
        type: "note_upsert",
        meeting_id: id,
        timestamp_ms: Date.now(),
        doc_json: noteDoc(text),
        content_md: text,
      });
      setNote("");
      setStatus("Note saved");
    } catch (error) {
      setStatus(errorMessage(error));
    }
  };

  return (
    <PopoverView
      capturing={capturing()}
      levels={levels()}
      note={note()}
      status={status()}
      warning={warning()}
      onToggleCapture={toggleCapture}
      onNote={setNote}
      onSaveNote={saveNote}
    />
  );
}
