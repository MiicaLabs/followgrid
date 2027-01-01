import { Button } from "@ui-sdk/solid/button";
import { Show } from "solid-js";
import type { AudioSourceDto, Warning } from "@followgrid/protocol-ts";
import { t } from "../i18n";
import { clock } from "../main/time";
import { warningText } from "../warnings";
import { Waveform } from "./Waveform";

interface PopoverViewProps {
  capturing: boolean;
  paused: boolean;
  title: string;
  /** Recorded time, paused time not counted. */
  elapsedMs: number;
  /** Recent peaks per source, oldest first. */
  history: Record<AudioSourceDto, number[]>;
  status: string;
  warning: Warning | null;
  /** A start or stop is under way. */
  busy?: boolean;
  onToggleCapture: () => void;
  onTogglePause: () => void;
}

const Icon = (props: { d: string; size?: number }) => (
  <svg viewBox="0 0 24 24" width={props.size ?? 15} height={props.size ?? 15} fill="currentColor" aria-hidden="true">
    <path d={props.d} />
  </svg>
);

const PAUSE = "M7 5h3.5v14H7zM13.5 5H17v14h-3.5z";
const PLAY = "M8 5v14l11-7z";
const STOP = "M7 7h10v10H7z";
const MIC =
  "M12 3a3 3 0 0 1 3 3v6a3 3 0 0 1-6 0V6a3 3 0 0 1 3-3zm-7 9h2a5 5 0 0 0 10 0h2a7 7 0 0 1-6 6.93V21h-2v-2.07A7 7 0 0 1 5 12z";

const Legend = () => (
  <div class="popover-legend">
    <span class="legend" data-source="mic">
      {t().popover.myVoice}
    </span>
    <span class="legend" data-source="system">
      {t().popover.systemAudio}
    </span>
  </div>
);

/** The tray popover: start, pause and stop, plus live levels. No transcript ever shows here. */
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

            <Button class="capture" data-variant="solid" disabled={props.busy} onClick={props.onToggleCapture}>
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

        <div class="controls">
          <button
            type="button"
            class="ctrl"
            aria-label={props.paused ? t().popover.resume : t().popover.pause}
            aria-keyshortcuts="Control+Shift+P Meta+Shift+P"
            disabled={props.busy}
            onClick={props.onTogglePause}
          >
            <Icon d={props.paused ? PLAY : PAUSE} />
          </button>
          <button
            type="button"
            class="ctrl ctrl-wide ctrl-stop"
            aria-label={t().popover.stop}
            disabled={props.busy}
            onClick={props.onToggleCapture}
          >
            <Icon d={STOP} />
            {props.busy ? t().popover.stopping : t().popover.stopShort}
          </button>
        </div>
      </Show>

      {/* Routine states are already visible in the controls; only feedback and errors get a line. */}
      <Show when={![t().popover.ready, t().popover.paused, t().popover.recording].includes(props.status)}>
        <p class="status" role="status">
          {props.status}
        </p>
      </Show>
    </main>
  );
}
