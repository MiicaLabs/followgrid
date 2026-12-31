import { createEffect, Show } from "solid-js";
import type { Warning } from "@followgrid/protocol-ts";
import { AudioOrb } from "../components/AudioOrb";
import { Button } from "../components/Button";
import { displayTitle, durationLabel } from "../rules/format";
import { t } from "../i18n";
import type { PopoverTarget } from "../ipc";
import { warningProblem } from "../rules/problems";
import { clock } from "../rules/time";
import { Icon } from "../components/Icon";
import { RecDot } from "../components/RecDot";
import { modifierKey } from "../rules/system";

export interface PopoverViewProps {
  /** The meeting being recorded. */
  capture: { title: string; paused: boolean } | null;
  /** Recorded time, paused time not counted. */
  elapsedMs: number;
  /** The meeting that was just stopped. */
  saved: { meetingId: string; title: string; durationMs: number } | null;
  /** What failed last: a start, reading the daemon, or any other command. */
  failure: { kind: "start" | "daemon" | "command"; message: string } | null;
  warning: Warning | null;
  /** A start or stop is under way. */
  busy?: boolean;
  onStart: () => void;
  onStop: () => void;
  onTogglePause: () => void;
  onRetry: () => void;
  /** Opens the main window, on a place when one is named. */
  onOpen: (to?: PopoverTarget) => void;
}

const MAIN = "h-11! w-full";
const ROW =
  "flex h-9.5 items-center justify-between rounded-control border-0 bg-transparent px-3 font-inter text-item text-text-primary hover:bg-fill-hover";

/** The menu bar panel: the state, one main button, then menu rows. No transcript ever shows here. */
export function PopoverView(props: PopoverViewProps) {
  // A failed start or an unreachable daemon takes the whole panel; a recording stays on screen.
  const failed = () => (!props.capture && props.failure?.kind !== "command" ? props.failure : null);
  const saved = () => (!props.capture && !failed() ? props.saved : null);
  const paused = () => props.capture?.paused ?? false;
  const title = () => {
    const words = t().popover;
    if (props.capture && props.busy) return words.stopping;
    if (props.capture) return paused() ? words.paused : words.recording;
    if (failed()) return failed()?.kind === "daemon" ? words.noAnswer : words.notStarted;
    return saved() ? words.meetingSaved : words.ready;
  };
  const line = () => {
    if (props.capture) return paused() ? t().popover.notRecorded : displayTitle(props.capture.title);
    if (failed()) return t().popover.failedNext;
    const last = saved();
    return last ? displayTitle(last.title) : t().popover.noBot;
  };
  // Beside the state: a warning from the daemon, or a command that failed while the panel stays.
  const note = () => {
    if (props.failure && !failed()) return t().failures.command;
    if (!props.warning) return null;
    const words = t().problems[warningProblem(props.warning.code, props.warning.message).id];
    return `${words.title}. ${words.text}`;
  };
  const main = () => {
    const meeting = saved();
    if (failed()) {
      return { label: t().popover.retry, run: failed()?.kind === "start" ? props.onStart : props.onRetry };
    }
    if (meeting) {
      return { label: t().popover.showMeeting, run: () => props.onOpen({ view: "meeting", meeting_id: meeting.meetingId }) };
    }
    return { label: t().popover.start, run: props.onStart };
  };

  let view!: HTMLElement;
  let focused = false;
  // A state change replaces the pressed button: the keyboard goes on from the first one, once the
  // command is over and its buttons can take the focus.
  createEffect(
    () => [title(), props.busy] as const,
    ([, busy]) => {
      if (!busy && focused && !view.contains(document.activeElement)) {
        view.querySelector<HTMLElement>("button")?.focus();
      }
    },
  );

  return (
    <main class="flex flex-col gap-4 px-5 pt-5 pb-3" ref={(element) => (view = element)} onFocusIn={() => (focused = true)}>
      <Show
        when={props.capture}
        fallback={
          <div class="flex items-center gap-4">
            <Show when={failed()} fallback={<AudioOrb share={45} size={56} />}>
              <Icon name="triangle-alert" size={24} />
            </Show>
            <div class="min-w-0 flex-1">
              <strong class="block text-strong" role="status">
                {title()}
              </strong>
              <p class="flex text-meta text-text-muted">
                <span class={failed() ? "line-clamp-3 wrap-anywhere" : "truncate"} title={line()}>
                  {line()}
                </span>
                <Show when={saved()}>
                  {(meeting) => <span class="flex-none whitespace-pre"> · {durationLabel(meeting().durationMs)}</span>}
                </Show>
              </p>
            </div>
          </div>
        }
      >
        <div>
          <p class="flex items-center gap-2" role="status">
            <RecDot state={paused() ? "paused" : "recording"} />
            {title()}
          </p>
          <time class="block text-clock-sm tabular-nums">{clock(props.elapsedMs)}</time>
          <p class="truncate text-meta text-text-muted" title={line()}>
            {line()}
          </p>
        </div>
      </Show>

      <Show when={note()}>
        {(text) => (
          <p class="flex gap-1.5 text-meta [&>.icon]:mt-0.75" role="alert">
            <Icon name="triangle-alert" size={14} />
            <span class="line-clamp-4 wrap-anywhere" title={text()}>
              {text()}
            </span>
          </p>
        )}
      </Show>

      <Show when={props.failure}>
        {(failure) => (
          <details class="text-text-secondary">
            <summary class="w-fit cursor-pointer">{t().problems.details}</summary>
            <code class="block max-h-24 overflow-auto wrap-anywhere select-text">{failure().message}</code>
          </details>
        )}
      </Show>

      <Show
        when={props.capture}
        fallback={
          <>
            <Button class={MAIN} variant="solid" disabled={props.busy} onClick={() => main().run()}>
              <Show when={!failed() && !saved()}>
                <RecDot />
              </Show>
              {main().label}
            </Button>
            <Show when={saved()}>
              <Button class={MAIN} disabled={props.busy} onClick={props.onStart}>
                {t().popover.newRecording}
              </Button>
            </Show>
          </>
        }
      >
        <div class="grid grid-cols-2 gap-2">
          <Button
            variant={paused() ? "solid" : "outline"}
            aria-keyshortcuts="Control+Shift+P Meta+Shift+P"
            disabled={props.busy}
            onClick={props.onTogglePause}
          >
            {paused() ? t().sidebar.resume : t().sidebar.pause}
          </Button>
          <Button variant={paused() ? "outline" : "solid"} disabled={props.busy} onClick={props.onStop}>
            {t().popover.stopShort}
          </Button>
        </div>
      </Show>

      <div class="flex flex-col border-t border-border-hairline pt-2">
        <button type="button" class={ROW} onClick={() => props.onOpen()}>
          {t().popover.open}
        </button>
        <button
          type="button"
          class={ROW}
          aria-keyshortcuts="Meta+, Control+,"
          onClick={() => props.onOpen({ view: "settings" })}
        >
          {t().sidebar.settings}
          <span class="text-meta text-text-muted" aria-hidden="true">
            {modifierKey()},
          </span>
        </button>
      </div>
    </main>
  );
}
