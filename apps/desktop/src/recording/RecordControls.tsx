import { Button } from "@ui-sdk/solid/button";
import { createEffect, Show } from "solid-js";
import { Icon } from "../components/Icon";
import { t } from "../i18n";
import { clock } from "../rules/time";

/** The start button and, while a call is recorded, its state and controls. */
export interface RecordProps {
  liveMeeting: string | null;
  livePaused: boolean;
  liveElapsedMs: number;
  /** A sound that no longer reaches the recording. */
  liveWarning: string | null;
  onTogglePause: () => void;
  onStop: () => void;
  onSelect: (id: string) => void;
  onNewRecording: () => void;
  /** The page shows its own start button. */
  noStart?: boolean;
}

/** In the sidebar, or at the top of the window while the sidebar is hidden. */
export function RecordControls(props: RecordProps) {
  let box!: HTMLDivElement;
  // Starting and stopping replace the pressed button: a keyboard user goes on from what took its place,
  // unless they have moved elsewhere while the command ran.
  let keyboard = false;
  const pressed = (event: MouseEvent, run: () => void) => {
    keyboard = event.detail === 0;
    run();
  };
  createEffect(
    () => props.liveMeeting !== null,
    () => {
      if (!keyboard) return;
      keyboard = false;
      // The sidebar and the top of the window each have these controls: only this copy takes the focus.
      setTimeout(() => {
        if (document.activeElement === document.body) box.querySelector<HTMLElement>(".new-recording, .live-head")?.focus();
      });
    },
  );
  return (
    <div class="record-controls" ref={(element) => (box = element)}>
      {/* The live card takes the start button's place: only one call is recorded at a time. */}
      <Show
        when={props.liveMeeting}
        fallback={
          <Show when={!props.noStart}>
            <Button class="new-recording" data-variant="solid" onClick={(event: MouseEvent) => pressed(event, props.onNewRecording)}>
              <span class="rec-dot" aria-hidden="true" />
              {t().sidebar.newRecording}
            </Button>
          </Show>
        }
      >
        {(id) => (
          <div class="live-card" data-paused={props.livePaused ? "" : undefined}>
            <Button class="live-head" data-variant="ghost" title={t().actions.openMeeting} onClick={() => props.onSelect(id())}>
              <span class="live-dot" aria-hidden="true" />
              <strong>{props.livePaused ? t().popover.paused : t().popover.recording}</strong>
              <time>{clock(props.liveElapsedMs)}</time>
            </Button>
            <Show when={props.livePaused}>
              <p class="live-still">{t().popover.notRecorded}</p>
            </Show>
            <Show when={props.liveWarning}>
              {(message) => (
                <p class="live-warning" role="alert">
                  <Icon name="triangle-alert" size={14} />
                  {message()}
                </p>
              )}
            </Show>
            {/* The same two buttons in both states, so the pressed one keeps the focus. */}
            <div class="live-controls">
              <Button data-variant={props.livePaused ? "solid" : undefined} onClick={props.onTogglePause}>
                {props.livePaused ? t().sidebar.resume : t().sidebar.pause}
              </Button>
              <Button
                data-variant={props.livePaused ? undefined : "solid"}
                onClick={(event: MouseEvent) => pressed(event, props.onStop)}
              >
                {t().popover.stopShort}
              </Button>
            </div>
          </div>
        )}
      </Show>
    </div>
  );
}
