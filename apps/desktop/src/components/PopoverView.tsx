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

const Icon = (props: { d: string; size?: number }) => (
  <svg viewBox="0 0 24 24" width={props.size ?? 15} height={props.size ?? 15} fill="currentColor" aria-hidden="true">
    <path d={props.d} />
  </svg>
);

const FLAG = "M5 3h2v18H5zM8 4h10l-2.5 4L18 12H8z";
const PAUSE = "M7 5h3.5v14H7zM13.5 5H17v14h-3.5z";
const PLAY = "M8 5v14l11-7z";
const STOP = "M7 7h10v10H7z";
const MIC =
  "M12 3a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3zm-7 9h2a5 5 0 0 0 10 0h2a7 7 0 0 1-6 6.93V21h-2v-2.07A7 7 0 0 1 5 12z";
const LOCK =
  "M7 10V7a5 5 0 0 1 10 0v3h1a1 1 0 0 1 1 1v9a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1v-9a1 1 0 0 1 1-1zm2 0h6V7a3 3 0 0 0-6 0z";

const Legend = () => (
  <div class="popover-legend">
    <span class="legend" data-source="mic">
      {t().popover.myVoice}
    </span>
    <span class="legend" data-source="system">
      {t().popover.systemAudio}
    </span>
    <span class="popover-local" title={t().popover.onThisDeviceHint}>
      <Icon d={LOCK} size={12} />
      {t().popover.onThisDevice}
    </span>
  </div>
);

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

      <Show
        when={props.capturing}
        fallback={
          <>
            <header class="popover-head">
              <strong class="popover-title">Followgrid</strong>
            </header>

            <section class="idle-hero">
              <span class="idle-orb" aria-hidden="true">
                <Icon d={MIC} size={26} />
              </span>
              <strong class="idle-title">{t().popover.idleTitle}</strong>
              <p class="idle-lead">{t().popover.idleLead}</p>
              <Legend />
            </section>

            <section class="idle-kinds">
              <p>{t().popover.kindsIntro}</p>
              <ul>
                <For each={NOTE_KINDS}>
                  {(kind) => (
                    <li data-kind={kind}>
                      <strong>{t().kinds[kind]}</strong>
                      <span>{t().popover.kindHints[kind]}</span>
                    </li>
                  )}
                </For>
              </ul>
            </section>

            <Button class="capture" data-variant="solid" onClick={props.onToggleCapture}>
              <span class="capture-dot" aria-hidden="true" />
              {t().popover.start}
            </Button>
          </>
        }
      >
        <header class="popover-head">
          <span class="rec" data-paused={props.paused ? "" : undefined}>
            {props.paused ? t().popover.paused : "REC"}
          </span>
          <strong class="popover-title" title={props.title}>
            {props.title}
          </strong>
          <time class="popover-timer">{clock(props.elapsedMs)}</time>
        </header>

        <section class="popover-wave" aria-label={t().popover.audioLevels}>
          <Waveform mic={props.paused ? [] : props.history.mic} system={props.paused ? [] : props.history.system} />
          <Legend />
        </section>

        <ol class="popover-notes" aria-label={t().popover.recent}>
          <For each={props.recent} fallback={<li class="hint">{t().popover.recentEmpty}</li>}>
            {(item) => (
              <li class="note">
                <time>{clock(item.atMs)}</time>
                <span class="note-text">{item.text}</span>
                <Show when={item.kind}>{(kind) => <span class="tag">{t().kinds[kind()]}</span>}</Show>
              </li>
            )}
          </For>
        </ol>

        <Input
          placeholder={t().popover.notePlaceholder}
          aria-label={t().popover.noteLabel}
          value={props.note}
          onValueChange={props.onNote}
          onKeyDown={(event: KeyboardEvent) => {
            if (event.key === "Enter" && !event.isComposing) props.onSaveNote();
          }}
        />

        <div class="kinds" role="group" aria-label={t().popover.kindGroup}>
          <For each={NOTE_KINDS}>
            {(kind) => (
              <button
                type="button"
                class="qtag"
                data-kind={kind}
                title={t().popover.kindHints[kind]}
                aria-pressed={props.kind === kind ? "true" : "false"}
                onClick={() => props.onKind(props.kind === kind ? null : kind)}
              >
                {t().kinds[kind]}
              </button>
            )}
          </For>
        </div>

        <div class="controls">
          <button
            type="button"
            class="ctrl ctrl-wide"
            title={t().popover.addMarker}
            aria-keyshortcuts="Control+Shift+M Meta+Shift+M"
            onClick={props.onAddMarker}
          >
            <Icon d={FLAG} />
            {t().popover.marker}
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
          <button type="button" class="ctrl ctrl-wide ctrl-stop" title={t().popover.stop} onClick={props.onToggleCapture}>
            <Icon d={STOP} />
            {t().popover.stopShort}
          </button>
        </div>
      </Show>

      <p class="status" role="status">
        {props.status}
      </p>
    </main>
  );
}
