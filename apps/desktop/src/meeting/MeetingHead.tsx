import { createEffect, createSignal, Show } from "solid-js";
import type { MeetingDto, SegmentDto } from "@followgrid/protocol-ts";
import { ICON_BUTTON } from "../components/Button";
import { Input } from "../components/Field";
import { Icon } from "../components/Icon";
import { t } from "../i18n";
import { renameMeeting } from "../ipc";
import { displayTitle, meetingMeta } from "../rules/format";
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
  onSeek: (ms: number) => void;
  onFailure: (failure: unknown) => void;
}

/** When the meeting was, its title, edited in place, and who spoke when. */
export function MeetingHead(props: MeetingHeadProps) {
  /** The endpoint that made the transcript, when it was not this computer. */
  const cloud = () => {
    const engine = parseEngine(props.meeting?.transcript_engine ?? null);
    return engine?.kind === "cloud" ? engine.host : null;
  };

  // The title is edited in place; the list refreshes once the daemon announces the change.
  const [draft, setDraft] = createSignal(props.title);
  const [renaming, setRenaming] = createSignal(false);
  createEffect(
    () => props.title,
    (title) => {
      setDraft(title);
    },
  );
  const rename = async () => {
    setRenaming(false);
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
    <header class="meeting-head" ref={props.ref}>
      <div class="meeting-kicker">
        <p class="meeting-meta">{props.meeting ? meetingMeta(props.meeting, props.paused) : ""}</p>
        <span class="meeting-source">
          <span>
            <Icon name="lock" size={14} />
            {t().meeting.capturedLocally}
          </span>
          <Show when={cloud()}>{(host) => <span>{t().meeting.transcribedBy(host())}</span>}</Show>
        </span>
      </div>
      <div class="title-row">
        <Show
          when={renaming()}
          fallback={
            <>
              {/* The line above gives the date; without it the stored title is shown. */}
              <h1 class="text-title">{props.meeting ? displayTitle(props.title) : props.title}</h1>
              <button
                type="button"
                class={ICON_BUTTON}
                aria-label={t().meeting.rename}
                onClick={() => setRenaming(true)}
              >
                <Icon name="pencil" />
              </button>
            </>
          }
        >
          <h1 class="text-title">
            <Input
              class="title-input"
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
      <Show when={!props.meeting?.voices_mixed && props.segments.length > 0}>
        <SpeechLanes segments={props.segments} durationMs={props.durationMs} onSeek={props.onSeek} />
      </Show>
    </header>
  );
}
