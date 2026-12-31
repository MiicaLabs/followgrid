import { createEffect, createSignal, Show, untrack } from "solid-js";
import type { MeetingDto, SegmentDto } from "@followgrid/protocol-ts";
import { AudioOrb } from "../components/AudioOrb";
import { ICON_BUTTON } from "../components/Button";
import { Input } from "../components/Field";
import { Icon } from "../components/Icon";
import { t } from "../i18n";
import { renameMeeting } from "../ipc";
import { providerOfHost } from "../main/providers";
import { meetingMeta, titleOnDay } from "../rules/format";
import { talkShare } from "../rules/talkShare";
import { SpeechLanes } from "./SpeechLanes";
import { parseEngine } from "./transcriptView";

interface MeetingHeadProps {
  ref: (element: HTMLElement) => void;
  meetingId: string;
  title: string;
  /** `null` when the meeting is not in the recent list. */
  meeting: MeetingDto | null;
  /** The call being recorded is paused. */
  paused: boolean;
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
  const source = () => {
    const engine = props.meeting?.transcript_state === "done" ? parseEngine(props.meeting.transcript_engine) : null;
    const by = engine && (engine.kind === "cloud" ? t().meeting.transcribedBy(providerOfHost(engine.host)) : t().meeting.transcribedHere);
    return [t().meeting.capturedLocally, by].filter(Boolean).join(". ");
  };
  /** Both voices known and told apart. */
  const voices = () => !props.meeting?.voices_mixed && props.segments.length > 0;

  // The title is edited in place; the list refreshes once the daemon announces the change.
  const [draft, setDraft] = createSignal(untrack(() => props.title));
  createEffect(
    () => props.title,
    (title) => {
      setDraft(title);
    },
  );
  const rename = async () => {
    props.onRenaming(false);
    const title = draft().trim();
    if (title === "" || title === props.title) {
      setDraft(props.title);
      return;
    }
    try {
      await renameMeeting(props.meetingId, title);
    } catch (failure) {
      setDraft(props.title);
      props.onFailure(failure);
    }
  };

  return (
    <header class="flex flex-col gap-5.5" ref={props.ref}>
      <div class="flex items-center gap-8">
        <div class="flex min-w-0 flex-1 flex-col gap-2.5">
          <p class="text-text-muted tabular-nums">{props.meeting ? meetingMeta(props.meeting, props.paused) : ""}</p>
          <div class="title-row text-title text-balance">
            <Show
              when={props.renaming}
              fallback={
                <>
                  <h1 class="inline text-title wrap-anywhere">
                    {props.meeting ? titleOnDay(props.meeting) : props.title}
                  </h1>{" "}
                  <button
                    type="button"
                    class={`${ICON_BUTTON} align-middle`}
                    aria-label={t().meeting.rename}
                    onClick={() => props.onRenaming(true)}
                  >
                    <Icon name="pencil" />
                  </button>
                </>
              }
            >
              <h1>
                <Input
                  class="title-input -ml-2 h-13! w-[calc(100%+16px)] px-1.75! text-title!"
                  type="text"
                  aria-label={t().meeting.titleLabel}
                  value={draft()}
                  maxlength={200}
                  ref={(field) => setTimeout(() => (field.focus(), field.select()))}
                  onValueChange={setDraft}
                  onBlur={() => void rename()}
                  onKeyDown={(event) => {
                    if (event.key !== "Enter" && event.key !== "Escape") return;
                    if (event.key === "Escape") setDraft(props.title);
                    const row = event.currentTarget.closest(".title-row");
                    event.currentTarget.blur();
                    // Back to the button that opened the field.
                    setTimeout(() => row?.querySelector<HTMLElement>(".icon-button")?.focus());
                  }}
                />
              </h1>
            </Show>
          </div>
          <p class="flex items-center gap-1.5 text-meta text-text-muted">
            <Icon name="lock" size={14} />
            {source()}
          </p>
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
