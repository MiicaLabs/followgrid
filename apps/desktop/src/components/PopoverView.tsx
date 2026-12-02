import { Button } from "@ui-sdk/solid/button";
import { Input } from "@ui-sdk/solid/input";
import { For, Show } from "solid-js";
import { NOTE_KINDS, type NoteKind } from "@followgrid/editor-core/note-kind";
import type { AudioSourceDto, Warning } from "@followgrid/protocol-ts";
import { t } from "../i18n";
import { clock } from "../main/time";
import { warningText } from "../warnings";
import { Waveform } from "./Waveform";

/** A marker or note saved from the popover during this recording. */
export interface RecentNote {
  /** Recorded time when it was saved, in ms. */
  atMs: number;
  kind: NoteKind | null;
  text: string;
}

interface PopoverViewProps {
  capturing: boolean;
  paused: boolean;
  title: string;
  /** Recorded time, paused time not counted. */
  elapsedMs: number;
  /** Kind the next marker or note will carry; `null` for none. */
  kind: NoteKind | null;
  onKind: (kind: NoteKind | null) => void;
  /** Recent peaks per source, oldest first. */
  history: Record<AudioSourceDto, number[]>;
  /** Newest last. */
  recent: RecentNote[];
  note: string;
  status: string;
  warning: Warning | null;
  onToggleCapture: () => void;
  onTogglePause: () => void;
  onAddMarker: () => void;
  onNote: (value: string) => void;
  onSaveNote: () => void;
}

const Icon = (props: { d: string }) => (
  <svg viewBox="0 0 24 24" width="15" height="15" fill="currentColor" aria-hidden="true">
    <path d={props.d} />
  </svg>
);

const FLAG = "M5 3h2v18H5zM8 4h10l-2.5 4L18 12H8z";
const PAUSE = "M7 5h3.5v14H7zM13.5 5H17v14h-3.5z";
const PLAY = "M8 5v14l11-7z";
const STOP = "M7 7h10v10H7z";
const LOCK =
  "M7 10V7a5 5 0 0 1 10 0v3h1a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1zm2 0h6V7a3 3 0 0 0-6 0z";

/** The tray popover: capture controls, live levels, the last markers and a quick note. No transcript ever shows here. */
export function PopoverView(props: PopoverViewProps) {
  return (
    <main class="popover">
      <Show when={props.warning}>
        {(current) => (
          <p class="notice" role="alert" title={warningText(current())}>
            <span class="notice-text">{warningText(current())}</span>
          </p>
        )}
      </Show>
      <header class="popover-head">
        <Show when={props.capturing} fallback={<strong class="popover-title">Followgrid</strong>}>
          <span class="rec" data-paused={props.paused ? "" : undefined}>
            {props.paused ? t().popover.paused : "REC"}
          </span>
          <strong class="popover-title" title={props.title}>
            {props.title}
          </strong>
          <time class="popover-timer">{clock(props.elapsedMs)}</time>
        </Show>
      </header>

      <section class="popover-wave" aria-label={t().popover.audioLevels}>
        <Waveform mic={props.paused ? [] : props.history.mic} system={props.paused ? [] : props.history.system} />
        <div class="popover-legend">
          <span class="legend" data-source="mic">
            {t().popover.myVoice}
          </span>
          <span class="legend" data-source="system">
            {t().popover.systemAudio}
          </span>
          <span class="popover-local" title={t().popover.onThisDeviceHint}>
            <Icon d={LOCK} />
            {t().popover.onThisDevice}
          </span>
        </div>
      </section>

      <ol class="popover-notes" aria-label={t().popover.recent}>
        <For each={props.recent} fallback={<li class="hint">{t().popover.recentEmpty}</li>}>
          {(item) => (
            <li class="note">
              <time>{clock(item.atMs)}</time>
              <span class="note-text">{item.text}</span>
              <Show when={item.kind}>{(kind) => <span class="tag">/{kind()}</span>}</Show>
            </li>
          )}
        </For>
      </ol>

      <Input
        placeholder={props.capturing ? t().popover.notePlaceholder : t().popover.noteIdle}
        aria-label={t().popover.noteLabel}
        disabled={!props.capturing}
        value={props.note}
        onValueChange={props.onNote}
        onKeyDown={(event: KeyboardEvent) => {
          if (event.key === "Enter" && !event.isComposing) props.onSaveNote();
        }}
      />

      <footer class="popover-foot">
        <Show when={props.capturing}>
          <div class="kinds" role="group" aria-label={t().popover.kindGroup}>
            <For each={NOTE_KINDS}>
              {(kind) => (
                <button
                  type="button"
                  class="qtag"
                  aria-pressed={props.kind === kind ? "true" : "false"}
                  disabled={!props.capturing}
                  onClick={() => props.onKind(props.kind === kind ? null : kind)}
                >
                  /{kind}
                </button>
              )}
            </For>
          </div>
        </Show>
        <Show
          when={props.capturing}
          fallback={
            <Button class="capture" data-variant="solid" onClick={props.onToggleCapture}>
              {t().popover.start}
            </Button>
          }
        >
          <div class="controls">
            <button
              type="button"
              class="ctrl"
              aria-label={t().popover.addMarker}
              title={t().popover.addMarker}
              aria-keyshortcuts="Control+Shift+M Meta+Shift+M"
              onClick={props.onAddMarker}
            >
              <Icon d={FLAG} />
            </button>
            <button
              type="button"
              class="ctrl"
              aria-label={props.paused ? t().popover.resume : t().popover.pause}
              title={props.paused ? t().popover.resume : t().popover.pause}
              aria-keyshortcuts="Control+Shift+P Meta+Shift+P"
              onClick={props.onTogglePause}
            >
              <Icon d={props.paused ? PLAY : PAUSE} />
            </button>
            <button
              type="button"
              class="ctrl ctrl-stop"
              aria-label={t().popover.stop}
              title={t().popover.stop}
              onClick={props.onToggleCapture}
            >
              <Icon d={STOP} />
            </button>
          </div>
        </Show>
      </footer>

      <p class="status" role="status">
        {props.status}
      </p>
    </main>
  );
}
