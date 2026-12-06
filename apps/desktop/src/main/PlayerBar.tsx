import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { Show } from "solid-js";
import { Icon } from "../components/Icon";
import { clock } from "./time";

interface PlayerBarProps {
  playable: boolean;
  playing: boolean;
  playedMs: number;
  durationMs: number;
  onToggle: () => void;
  /** Moves the playhead without starting playback. */
  onSeek: (ms: number) => void;
  /** Forces a platform look; the app leaves it unset and follows the window. */
  os?: "macos" | "windows" | "linux";
}

/** Play or pause, a seek slider and the elapsed and total time, for the audio element it sits beside. */
export function PlayerBar(props: PlayerBarProps) {
  return (
    <section class="player-bar" data-os={props.os} aria-label={t().player.label}>
      <Show when={props.playable} fallback={<p class="empty">{t().player.none}</p>}>
        <Button
          class="player-play"
          data-variant="solid"
          aria-label={props.playing ? t().player.pause : t().player.play}
          onClick={props.onToggle}
        >
          <Icon name={props.playing ? "pause" : "play"} filled />
        </Button>
        <input
          class="player-slider"
          type="range"
          aria-label={t().player.seek}
          min="0"
          max={props.durationMs}
          step="any"
          value={props.playedMs}
          style={{ "--progress": `${props.durationMs > 0 ? Math.min(100, (props.playedMs / props.durationMs) * 100) : 0}%` }}
          disabled={props.durationMs <= 0}
          onInput={(event) => props.onSeek(Number(event.currentTarget.value))}
        />
        <span class="player-time">
          <span class="player-time-now">{clock(props.playedMs)}</span> / {clock(props.durationMs)}
        </span>
      </Show>
    </section>
  );
}
