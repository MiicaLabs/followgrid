import { For } from "solid-js";
import type { AudioSourceDto, SegmentDto } from "@followgrid/protocol-ts";
import { t } from "../i18n";
import { speakerLabel } from "../rules/format";
import { talkShare } from "../rules/talkShare";
import { laneBars, stripLength } from "./transcriptView";

interface SpeechLanesProps {
  segments: SegmentDto[];
  /** Length of the audio once the player knows it, else 0. */
  durationMs: number;
  onSeek: (ms: number) => void;
}

const VOICES: AudioSourceDto[] = ["mic", "system"];

/** Who spoke when: one thin lane per voice. A click in a track moves the player there; the keyboard has the player's slider. */
export function SpeechLanes(props: SpeechLanesProps) {
  const total = () => stripLength(props.segments, props.durationMs);
  const share = () => talkShare(props.segments);

  const seek = (event: MouseEvent) => {
    const track = (event.currentTarget as HTMLElement).querySelector("[data-track]")?.getBoundingClientRect();
    const at = track ? (event.clientX - track.left) / track.width : -1;
    // The names and the shares are not a moment of the call.
    if (at >= 0 && at <= 1) props.onSeek(Math.round(at * total()));
  };

  return (
    <div
      class="flex cursor-pointer flex-col text-meta"
      role="img"
      aria-label={`${t().transcript.strip}, ${VOICES.map((source) => `${speakerLabel(source)} ${share()[source]} %`).join(", ")}`}
      title={t().transcript.seekHint}
      onClick={seek}
    >
      <For each={VOICES}>
        {(source) => (
          <span class="grid h-6.5 grid-cols-[150px_minmax(0,1fr)_44px] items-center gap-3.5 @max-[600px]/detail:grid-cols-[132px_minmax(0,1fr)_40px]">
            <span class="truncate">{speakerLabel(source)}</span>
            {/* Lighter than the other tracks: orange reads 3:1 on it. */}
            <span class="relative h-2 rounded-pill bg-surface-sunken" data-track>
              <For each={laneBars(props.segments, source, total())}>
                {(bar) => (
                  <i
                    class={`absolute inset-y-0 min-w-0.75 rounded-pill ${source === "mic" ? "bg-audio-me" : "bg-audio-system"}`}
                    style={{ left: `${bar.left * 100}%`, width: `${bar.width * 100}%` }}
                  />
                )}
              </For>
            </span>
            <span class="text-right text-text-muted tabular-nums">{share()[source]} %</span>
          </span>
        )}
      </For>
    </div>
  );
}
