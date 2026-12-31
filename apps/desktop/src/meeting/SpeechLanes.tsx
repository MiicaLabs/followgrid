import { For } from "solid-js";
import type { AudioSourceDto, SegmentDto } from "@followgrid/protocol-ts";
import { t } from "../i18n";
import { laneBars, stripLength, talkShare } from "./transcriptView";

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
  const name = (source: AudioSourceDto) => (source === "mic" ? t().transcript.you : t().transcript.others);

  const seek = (event: MouseEvent) => {
    const track = (event.currentTarget as HTMLElement).querySelector(".lane-track")?.getBoundingClientRect();
    const at = track ? (event.clientX - track.left) / track.width : -1;
    // The names and the shares are not a moment of the call.
    if (at >= 0 && at <= 1) props.onSeek(Math.round(at * total()));
  };

  return (
    <div
      class="lanes"
      role="img"
      aria-label={`${t().transcript.strip}, ${VOICES.map((source) => `${name(source)} ${share()[source]} %`).join(", ")}`}
      title={t().transcript.seekHint}
      onClick={seek}
    >
      <For each={VOICES}>
        {(source) => (
          <span class="lane" data-source={source}>
            <span class="lane-name">{name(source)}</span>
            <span class="lane-track">
              <For each={laneBars(props.segments, source, total())}>
                {(bar) => <i style={{ left: `${bar.left * 100}%`, width: `${bar.width * 100}%` }} />}
              </For>
            </span>
            <span class="lane-share">{share()[source]} %</span>
          </span>
        )}
      </For>
    </div>
  );
}
