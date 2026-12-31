import { Button } from "@ui-sdk/solid/button";
import { createEffect, Show } from "solid-js";
import type { Warning } from "@followgrid/protocol-ts";
import { displayTitle, durationLabel } from "../rules/format";
import { t } from "../i18n";
import type { PopoverTarget } from "../ipc";
import { warningProblem } from "../rules/problems";
import { clock } from "../rules/time";
import { Icon } from "../components/Icon";
import { modifierKey } from "../sidebar/Sidebar";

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

/** The menu bar panel: the state, one main button, then menu rows. No transcript ever shows here. */
export function PopoverView(props: PopoverViewProps) {
  // A failed start or an unreachable daemon takes the whole panel; a recording stays on screen.
  const failed = () => (!props.capture && props.failure?.kind !== "command" ? props.failure : null);
  const saved = () => (!props.capture && !failed() ? props.saved : null);
  const paused = () => props.capture?.paused ?? false;
  const title = () => {
    const words = t().popover;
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
    <main class="tray" ref={(element) => (view = element)} onFocusIn={() => (focused = true)}>
      <div class="tray-head" data-paused={paused() ? "" : undefined} data-failed={failed() ? "" : undefined}>
        <Show
          when={props.capture || failed()}
          fallback={
            <span class="brand-mark" role="img" aria-label="Followgrid">
              <Icon name="audio-lines" size={15} />
            </span>
          }
        >
          <span class="tray-mark" aria-hidden="true">
            <Show when={failed()} fallback={<span class="tray-dot" />}>
              <Icon name="triangle-alert" size={14} />
            </Show>
          </span>
        </Show>
        <strong class="tray-title" role="status">
          {title()}
        </strong>
        <Show when={props.capture}>
          <time class="tray-time">{clock(props.elapsedMs)}</time>
        </Show>
        <p class="tray-line">
          <span title={line()}>{line()}</span>
          <Show when={saved()}>{(meeting) => <span class="tray-length">· {durationLabel(meeting().durationMs)}</span>}</Show>
        </p>
      </div>

      <Show when={note()}>
        {(text) => (
          <p class="tray-note" data-tone={props.failure ? "error" : undefined} role="alert">
            <Icon name="triangle-alert" size={14} />
            <span title={text()}>{text()}</span>
          </p>
        )}
      </Show>

      <Show when={props.failure}>
        {(failure) => (
          <details class="tray-details">
            <summary>{t().problems.details}</summary>
            <code>{failure().message}</code>
          </details>
        )}
      </Show>

      <Show
        when={props.capture}
        fallback={
          <Button class="tray-main" data-variant="solid" disabled={props.busy} onClick={() => main().run()}>
            <Show when={!failed() && !saved()}>
              <span class="tray-dot" aria-hidden="true" />
            </Show>
            {main().label}
          </Button>
        }
      >
        <div class="tray-actions">
          <Button
            data-variant={paused() ? "solid" : undefined}
            aria-keyshortcuts="Control+Shift+P Meta+Shift+P"
            disabled={props.busy}
            onClick={props.onTogglePause}
          >
            {paused() ? t().sidebar.resume : t().sidebar.pause}
          </Button>
          <Button data-variant={paused() ? undefined : "solid"} disabled={props.busy} onClick={props.onStop}>
            {props.busy ? t().popover.stopping : t().popover.stopShort}
          </Button>
        </div>
      </Show>

      <div class="tray-rows">
        <Show when={saved()}>
          <button type="button" class="tray-row" disabled={props.busy} onClick={props.onStart}>
            {t().popover.newRecording}
          </button>
        </Show>
        <button type="button" class="tray-row" onClick={() => props.onOpen()}>
          {t().popover.open}
        </button>
        <button
          type="button"
          class="tray-row"
          aria-keyshortcuts="Meta+, Control+,"
          onClick={() => props.onOpen({ view: "settings" })}
        >
          {t().sidebar.settings}
          <span class="tray-keys" aria-hidden="true">
            {modifierKey()},
          </span>
        </button>
      </div>
    </main>
  );
}
