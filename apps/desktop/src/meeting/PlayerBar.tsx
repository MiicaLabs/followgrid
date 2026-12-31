import { Button } from "../components/Button";
import { language, t } from "../i18n";
import { Show } from "solid-js";
import { Icon } from "../components/Icon";
import { paddedClock } from "../rules/time";
import { speedLabel } from "./playerView";

interface PlayerBarProps {
  playable: boolean;
  playing: boolean;
  playedMs: number;
  durationMs: number;
  onToggle: () => void;
  onBack: () => void;
  /** Playback speed and the move to the next one. */
  rate: number;
  onRate: () => void;
  /** Moves the playhead without starting playback. */
  onSeek: (ms: number) => void;
  /** Forces a platform look; the app leaves it unset and follows the window. */
  os?: "macos" | "windows" | "linux";
}

/** Play or pause, back 10 s, a seek slider with the elapsed and total time and the speed, for the audio element it sits beside. */
export function PlayerBar(props: PlayerBarProps) {
  return (
    <div class="player-dock">
      <section class="player-bar" data-os={props.os} aria-label={t().player.label}>
        <Show when={props.playable} fallback={<p class="text-text-secondary">{t().player.none}</p>}>
          <Button
            class="player-play"
            variant="solid"
            aria-label={props.playing ? t().player.pause : t().player.play}
            onClick={props.onToggle}
          >
            <Icon name={props.playing ? "pause" : "play"} filled />
          </Button>
          <Button class="player-back" variant="ghost" aria-label={t().player.back} onClick={props.onBack}>
            <Icon name="rotate-ccw" />
            <span aria-hidden="true">10</span>
          </Button>
          <span class="player-time player-time-now">{paddedClock(props.playedMs)}</span>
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
          <span class="player-time">{paddedClock(props.durationMs)}</span>
          <Button class="player-speed" aria-label={t().player.speed} onClick={props.onRate}>
            {speedLabel(props.rate, language() === "fr")}
          </Button>
        </Show>
      </section>
    </div>
  );
}
