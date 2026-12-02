import { Button } from "@ui-sdk/solid/button";
import { Input } from "@ui-sdk/solid/input";
import { Meter, MeterIndicator, MeterLabel, MeterTrack } from "@ui-sdk/solid/meter";
import { Show } from "solid-js";
import type { AudioSourceDto, Warning } from "@followgrid/protocol-ts";
import { warningText } from "../warnings";

interface PopoverViewProps {
  capturing: boolean;
  paused: boolean;
  levels: Record<AudioSourceDto, number>;
  note: string;
  status: string;
  warning: Warning | null;
  onToggleCapture: () => void;
  onTogglePause: () => void;
  onAddMarker: () => void;
  onNote: (value: string) => void;
  onSaveNote: () => void;
}

/** The tray popover: capture controls, input levels and a quick note. No transcript ever shows here. */
export function PopoverView(props: PopoverViewProps) {
  return (
    <main class="popover">
      <Show when={props.warning}>
        {(current) => (
          <p class="notice" role="alert">
            {warningText(current())}
          </p>
        )}
      </Show>
      <header class="popover-head">
        <Show when={props.capturing} fallback={<span class="popover-title">Followgrid</span>}>
          <span class="rec">{props.paused ? "Paused" : "REC"}</span>
        </Show>
      </header>
      <Button
        class="capture"
        data-variant={props.capturing ? undefined : "solid"}
        data-recording={props.capturing ? "" : undefined}
        onClick={props.onToggleCapture}
      >
        {props.capturing ? "Stop capture" : "Start capture"}
      </Button>
      <Button
        disabled={!props.capturing}
        aria-keyshortcuts="Control+Shift+P Meta+Shift+P"
        onClick={props.onTogglePause}
      >
        {props.paused ? "Resume capture" : "Pause capture"}
      </Button>
      <Button
        disabled={!props.capturing}
        aria-keyshortcuts="Control+Shift+M Meta+Shift+M"
        onClick={props.onAddMarker}
      >
        Add marker
      </Button>

      <section class="levels" aria-label="Audio levels">
        <Meter data-source="mic" value={props.levels.mic}>
          <MeterLabel>Mic</MeterLabel>
          <MeterTrack>
            <MeterIndicator />
          </MeterTrack>
        </Meter>
        <Meter data-source="system" value={props.levels.system}>
          <MeterLabel>System</MeterLabel>
          <MeterTrack>
            <MeterIndicator />
          </MeterTrack>
        </Meter>
      </section>

      <Input
        placeholder={props.capturing ? "Quick note, Enter to save" : "Start a capture to take notes"}
        aria-label="Quick note"
        disabled={!props.capturing}
        value={props.note}
        onValueChange={props.onNote}
        onKeyDown={(event: KeyboardEvent) => {
          if (event.key === "Enter" && !event.isComposing) props.onSaveNote();
        }}
      />

      <p class="status" role="status">
        {props.status}
      </p>
    </main>
  );
}
