import { createEffect, Show } from "solid-js";
import { Button } from "../components/Button";
import { Icon } from "../components/Icon";
import { RecDot } from "../components/RecDot";
import { t } from "../i18n";
import { clock } from "../rules/time";

/** The start button and, while a call is recorded, its state and controls. */
export interface RecordProps {
  liveMeeting: string | null;
  livePaused: boolean;
  /** The recording is being saved. */
  liveStopping: boolean;
  liveElapsedMs: number;
  /** A sound that no longer reaches the recording, unless the page says it. */
  liveWarning: { title: string; text: string } | null;
  onTogglePause: () => void;
  onStop: () => Promise<void>;
  onSelect: (id: string) => void;
  onNewRecording: () => void;
  /** The page shows its own start button. */
  noStart?: boolean;
}

/** In the sidebar, or on one line at the top of the window (`inline`) while the sidebar is hidden. */
export function RecordControls(props: RecordProps & { inline?: boolean }) {
  let box!: HTMLDivElement;
  // Starting and stopping replace the pressed button: a keyboard user goes on from what took its place,
  // unless they have moved elsewhere while the command ran.
  let keyboard = false;
  const pressed = <T,>(event: MouseEvent, run: () => T) => {
    keyboard = event.detail === 0;
    return run();
  };
  const state = () => {
    if (props.liveStopping) return t().popover.stopping;
    return props.livePaused ? t().popover.paused : t().popover.recording;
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
    <div class="contents" ref={(element) => (box = element)}>
      {/* The live card takes the start button's place: only one call is recorded at a time. */}
      <Show
        when={props.liveMeeting}
        fallback={
          <Show when={!props.noStart}>
            <Button
              class={`new-recording ${props.inline ? "" : "h-11! w-full flex-none"}`}
              variant="solid"
              size={props.inline ? "sm" : "md"}
              onClick={(event: MouseEvent) => pressed(event, props.onNewRecording)}
            >
              <RecDot />
              {t().sidebar.newRecording}
            </Button>
          </Show>
        }
      >
        {(id) => (
          <div class={props.inline ? "contents" : "grid flex-none gap-3 rounded-group bg-surface-canvas p-4 shadow-segment"}>
            <button
              type="button"
              class="live-head -mx-2 flex h-8 cursor-default items-center gap-2 rounded-control border-0 bg-transparent px-2 font-inter text-label text-text-primary hover:bg-fill-hover"
              title={t().actions.openMeeting}
              onClick={() => props.onSelect(id())}
            >
              <RecDot state={props.livePaused ? "paused" : "recording"} />
              <span class="flex-1 text-left">{state()}</span>
              <time class="font-geist-mono text-base">{clock(props.liveElapsedMs)}</time>
            </button>
            <Show when={props.livePaused}>
              <p class="text-meta text-text-muted">{t().popover.notRecorded}</p>
            </Show>
            <Show when={props.liveWarning}>
              {(warning) => (
                <p class={`flex gap-1.5 text-meta [&>.icon]:mt-0.75 ${props.inline ? "order-1 basis-full" : ""}`} role="alert">
                  <Icon name="triangle-alert" size={14} />
                  {`${warning().title}. ${warning().text}`}
                </p>
              )}
            </Show>
            {/* The same two buttons in both states, so the pressed one keeps the focus. */}
            <div class={`grid grid-cols-2 gap-2 ${props.inline ? "" : "w-full"}`}>
              <Button size="sm" variant={props.livePaused ? "solid" : "outline"} disabled={props.liveStopping} onClick={props.onTogglePause}>
                {props.livePaused ? t().sidebar.resume : t().sidebar.pause}
              </Button>
              <Button
                size="sm"
                variant={props.livePaused || props.liveStopping ? "outline" : "solid"}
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
