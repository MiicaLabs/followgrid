import { Button } from "@ui-sdk/solid/button";
import { Input } from "@ui-sdk/solid/input";
import { Meter, MeterIndicator, MeterLabel, MeterTrack } from "@ui-sdk/solid/meter";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { createSignal, onSettled, Show } from "solid-js";
import type { AudioSourceDto, Event, Warning } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { dispatch, dispatchExpecting, errorMessage } from "../ipc";
import { warningText } from "../warnings";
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
        setStatus("Processing the meeting");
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
    <main class="popover">
      <Show when={warning()}>
        {(current) => (
          <p class="warning" role="alert">
            {warningText(current())}
          </p>
        )}
      </Show>
      <Button class="capture" data-recording={capturing() ? "" : undefined} onClick={toggleCapture}>
        {capturing() ? "Stop capture" : "Start capture"}
      </Button>

      <section class="levels" aria-label="Audio levels">
        <Meter value={levels().mic}>
          <MeterLabel>Mic</MeterLabel>
          <MeterTrack>
            <MeterIndicator />
          </MeterTrack>
        </Meter>
        <Meter value={levels().system}>
          <MeterLabel>System</MeterLabel>
          <MeterTrack>
            <MeterIndicator />
          </MeterTrack>
        </Meter>
      </section>

      <Input
        class="note"
        placeholder={capturing() ? "Quick note, Enter to save" : "Start a capture to take notes"}
        aria-label="Quick note"
        disabled={!capturing()}
        value={note()}
        onValueChange={setNote}
        onKeyDown={(event: KeyboardEvent) => {
          if (event.key === "Enter") void saveNote();
        }}
      />

      <p class="status" role="status">
        {status()}
      </p>
    </main>
  );
}
