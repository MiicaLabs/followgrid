import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { Show } from "solid-js";
import { clock } from "./time";

interface PlayerBarProps {
  playable: boolean;
  playing: boolean;
  playedMs: number;
  durationMs: number;
  onToggle: () => void;
  /** Moves the playhead without starting playback. */
  onSeek: (ms: number) => void;
}

/** Play or pause, a seek slider and the elapsed and total time, for the audio element it sits beside. */
export function PlayerBar(props: PlayerBarProps) {
  return (
    <section class="player-bar" aria-label={t().player.label}>
      <Show when={props.playable} fallback={<p class="empty">{t().player.none}</p>}>
        <Button
          class="player-play"
          data-variant="solid"
          aria-label={props.playing ? t().player.pause : t().player.play}
          onClick={props.onToggle}
        >
          <svg viewBox="0 0 24 24" width="16" height="16" fill="currentColor" aria-hidden="true">
            <path d={props.playing ? "M7 5h3.5v14H7zM13.5 5H17v14h-3.5z" : "M8 5.5v13l11-6.5-11-6.5Z"} />
          </svg>
        </Button>
        <input
          class="player-slider"
          type="range"
          aria-label={t().player.seek}
          min="0"
          max={props.durationMs}
          step="any"
          value={props.playedMs}
          disabled={props.durationMs <= 0}
          onInput={(event) => props.onSeek(Number(event.currentTarget.value))}
        />
        <span class="player-time">
          {clock(props.playedMs)} / {clock(props.durationMs)}
        </span>
      </Show>
    </section>
  );
}
