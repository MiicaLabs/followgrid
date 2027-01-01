import { Show } from "solid-js";
import type { MeetingDto, SegmentDto } from "@followgrid/protocol-ts";
import { AudioOrb } from "../components/AudioOrb";
import { Icon } from "../components/Icon";
import { t } from "../i18n";
import { meetingMeta } from "../rules/format";
import { talkShare } from "../rules/talkShare";
import { MeetingTitle } from "./MeetingTitle";
import { SpeechLanes } from "./SpeechLanes";

interface MeetingHeadProps {
  meetingId: string;
  title: string;
  /** `null` when the meeting is not in the recent list. */
  meeting: MeetingDto | null;
  segments: SegmentDto[];
  durationMs: number;
  /** The title is being edited, from its pencil or from the menu. */
  renaming: boolean;
  onRenaming: (renaming: boolean) => void;
  playing: boolean;
  /** Plays or pauses; not set while there is nothing to play. */
  onPlay?: () => void;
  onSeek: (ms: number) => void;
  onFailure: (failure: unknown) => void;
}

/** The meeting's sound mark, which plays it. */
function PlayOrb(props: { share: number; interrupted: boolean; playing: boolean; onPlay?: () => void }) {
  const orb = () => <AudioOrb share={props.share} size={148} state={props.interrupted ? "interrupted" : undefined} />;
  return (
    <Show when={props.onPlay} fallback={orb()}>
      <button
        type="button"
        class="relative flex-none cursor-pointer rounded-full border-0 bg-transparent p-0 focus-visible:outline-offset-2"
        aria-label={props.playing ? t().player.pause : t().player.play}
        onClick={() => props.onPlay?.()}
      >
        {orb()}
        <span class="absolute inset-0 m-auto grid size-11.5 place-items-center rounded-full bg-canvas-veil text-text-primary">
          <Icon name={props.playing ? "pause" : "play"} size={20} filled />
        </span>
      </button>
    </Show>
  );
}

/** When the meeting was, its title, edited in place, its sound mark and who spoke when. */
export function MeetingHead(props: MeetingHeadProps) {
  /** Both voices known and told apart. */
  const voices = () => !props.meeting?.voices_mixed && props.segments.length > 0;

  return (
    <header class="flex flex-col gap-5.5">
      <div class="flex items-center gap-8">
        <div class="flex min-w-0 flex-1 flex-col gap-2.5">
          <p class="text-text-muted tabular-nums">{props.meeting ? meetingMeta(props.meeting) : ""}</p>
          <MeetingTitle
            meetingId={props.meetingId}
            title={props.title}
            meeting={props.meeting}
            renaming={props.renaming}
            onRenaming={props.onRenaming}
            onFailure={props.onFailure}
          />
        </div>
        <Show when={props.meeting?.status !== "recording"}>
          <PlayOrb
            share={voices() ? talkShare(props.segments).mic : 50}
            interrupted={props.meeting?.status === "failed"}
            playing={props.playing}
            onPlay={props.onPlay}
          />
        </Show>
      </div>
      <Show when={voices()}>
        <SpeechLanes segments={props.segments} durationMs={props.durationMs} onSeek={props.onSeek} />
      </Show>
    </header>
  );
}
