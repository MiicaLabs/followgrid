import { t } from "../i18n";
import { For, Show } from "solid-js";
import type { MeetingStatusDto, SegmentDto } from "@followgrid/protocol-ts";
import { Citation } from "./Citation";
import { EmptyState } from "./EmptyState";

interface TranscriptProps {
  segments: SegmentDto[];
  /** Index of the line being played, or -1. */
  active: number;
  status: MeetingStatusDto | null;
  onSeek: (ms: number) => void;
  onOpenSettings: () => void;
}

export function Transcript(props: TranscriptProps) {
  return (
    <section class="transcript" aria-label={t().transcript.label}>
      <Show
        when={props.segments.length > 0}
        fallback={<EmptyState what="transcript" status={props.status} onOpenSettings={props.onOpenSettings} />}
      >
        <ol>
          <For each={props.segments}>
            {(segment, index) => (
              <li class="line" data-active={index() === props.active ? "" : undefined}>
                <Citation atMs={segment.start_ms} kind="transcript" onSeek={props.onSeek} />
                <span class="speaker">{segment.source === "mic" ? t().transcript.you : t().transcript.others}</span>
                <span>{segment.text}</span>
              </li>
            )}
          </For>
        </ol>
      </Show>
    </section>
  );
}
