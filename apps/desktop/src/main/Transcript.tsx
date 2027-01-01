import { t } from "../i18n";
import { For, Show } from "solid-js";
import type { MeetingDto, SegmentDto } from "@followgrid/protocol-ts";
import { Citation } from "./Citation";
import { EmptyState } from "./EmptyState";

interface TranscriptProps {
  segments: SegmentDto[];
  /** Index of the line being played, or -1. */
  active: number;
  /** `null` when the meeting is not in the recent list. */
  meeting: MeetingDto | null;
  onSeek: (ms: number) => void;
  onOpenSettings: () => void;
  onTranscribe: () => void;
}

export function Transcript(props: TranscriptProps) {
  return (
    <section class="transcript" aria-label={t().transcript.label}>
      <Show
        when={props.segments.length > 0}
        fallback={(
          <EmptyState
            what="transcript"
            meeting={props.meeting}
            onOpenSettings={props.onOpenSettings}
            onRetry={props.onTranscribe}
          />
        )}
      >
        <Show when={props.meeting?.voices_mixed}>
          <p class="hint">{t().transcript.mixed}</p>
        </Show>
        <ol>
          <For each={props.segments}>
            {(segment, index) => (
              <li class="line" data-active={index() === props.active ? "" : undefined}>
                <Citation atMs={segment.start_ms} kind="transcript" onSeek={props.onSeek} />
                <Show when={!props.meeting?.voices_mixed}>
                  <span class="speaker">{segment.source === "mic" ? t().transcript.you : t().transcript.others}</span>
                </Show>
                <span>{segment.text}</span>
              </li>
            )}
          </For>
        </ol>
      </Show>
    </section>
  );
}
