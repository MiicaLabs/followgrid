import { For, Show } from "solid-js";
import type { MeetingDto } from "@followgrid/protocol-ts";
import { AudioOrb } from "../components/AudioOrb";
import { Button } from "../components/Button";
import { LevelBars } from "../components/LevelBars";
import { RecDot } from "../components/RecDot";
import { StateCard } from "../components/StateCard";
import { t } from "../i18n";
import { createLevels } from "../recording/createLevels";
import type { Recording } from "../recording/createRecording";
import { clock } from "../rules/time";
import { MeetingTitle } from "./MeetingTitle";

/** What the page of the call being recorded shows and controls. */
export type LiveCall = Pick<Recording, "elapsedMs" | "paused" | "stopping" | "warning" | "togglePause" | "stop">;

interface LiveHeadProps {
  live: LiveCall;
  /** `null` until the list has read the meeting that has just started. */
  meeting: MeetingDto | null;
  renaming: boolean;
  onRenaming: (renaming: boolean) => void;
  onStop: (event: MouseEvent) => Promise<void> | undefined;
  onFailure: (failure: unknown) => void;
}

/** The head of the meeting while it is recorded: its time, its controls and what each source carries. */
export function LiveHead(props: LiveHeadProps) {
  const { levels, heard } = createLevels();
  const state = () => {
    if (props.live.stopping()) return t().popover.stopping;
    if (props.live.paused()) return `${t().popover.paused} · ${t().popover.notRecorded}`;
    const sound = props.meeting && (props.meeting.capture_app ?? t().captureApp.wholeSystem);
    return [t().popover.recording, sound].filter(Boolean).join(" · ");
  };
  return (
    <header class="flex flex-col items-center gap-6.5 text-center [@media(max-height:760px)]:gap-4.5">
      <div class="[@media(max-height:760px)]:*:[--orb-size:120px]!">
        <AudioOrb share={45} size={210} state={props.live.paused() ? undefined : "recording"} />
      </div>
      <div class="flex max-w-full flex-col items-center gap-1.5">
        <time class="text-clock tabular-nums">{clock(props.live.elapsedMs())}</time>
        <p class="flex items-center gap-2" role="status">
          <RecDot state={props.live.paused() ? "paused" : "recording"} />
          {state()}
        </p>
        <Show when={props.meeting}>
          {(meeting) => (
            <MeetingTitle
              compact
              meetingId={meeting().id}
              title={meeting().title}
              meeting={meeting()}
              renaming={props.renaming}
              onRenaming={props.onRenaming}
              onFailure={props.onFailure}
            />
          )}
        </Show>
      </div>
      {/* The same two buttons in both states, so the pressed one keeps the focus. */}
      <div class="flex gap-3">
        <Button
          size="lg"
          variant={props.live.paused() ? "solid" : "outline"}
          disabled={props.live.stopping()}
          onClick={props.live.togglePause}
        >
          {props.live.paused() ? t().sidebar.resume : t().sidebar.pause}
        </Button>
        <Button
          size="lg"
          variant={props.live.paused() || props.live.stopping() ? "outline" : "solid"}
          onClick={props.onStop}
        >
          {t().popover.stopShort}
        </Button>
      </div>
      <div class="grid w-full grid-cols-2 gap-8 text-left">
        <For each={["mic", "system"] as const}>
          {(source) => (
            <div class="flex min-w-0 flex-col gap-2">
              <p class="flex justify-between gap-2 text-meta">
                {t().permissions[source]}
                <Show when={heard()[source]}>
                  <span class="text-text-muted">{t().meeting.heard}</span>
                </Show>
              </p>
              <LevelBars source={source} level={levels()[source]} label={t().permissions[source]} />
            </div>
          )}
        </For>
      </div>
      <Show when={props.live.warning()}>
        {(warning) => (
          <div class="w-full text-left">
            <StateCard role="alert" title={warning().title} text={warning().text} />
          </div>
        )}
      </Show>
    </header>
  );
}
