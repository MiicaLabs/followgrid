import { For } from "solid-js";
import type { SegmentDto } from "@followgrid/protocol-ts";
import { Citation } from "./Citation";

interface TranscriptProps {
  segments: SegmentDto[];
  /** Index of the line being played, or -1. */
  active: number;
  onSeek: (ms: number) => void;
}

export function Transcript(props: TranscriptProps) {
  return (
    <section class="transcript" aria-label="Transcript">
      <h2>Transcript</h2>
      <ol>
        <For each={props.segments} fallback={<li class="empty">No transcript</li>}>
          {(segment, index) => (
            <li class="line" data-active={index() === props.active ? "" : undefined}>
              <Citation atMs={segment.start_ms} kind="transcript" onSeek={props.onSeek} />
              <span class="speaker">{segment.source === "mic" ? "You" : "Others"}</span>
              <span>{segment.text}</span>
            </li>
          )}
        </For>
      </ol>
    </section>
  );
}
