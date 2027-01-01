import { Button, ICON_BUTTON } from "../components/Button";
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
}

/** A thin line, black up to the playhead, and a small knob. */
const SLIDER =
  "h-4 min-w-0 flex-1 appearance-none bg-transparent [&::-webkit-slider-runnable-track]:h-1 " +
  "[&::-webkit-slider-runnable-track]:rounded-pill " +
  "[&::-webkit-slider-runnable-track]:bg-[linear-gradient(to_right,var(--color-text-primary)_var(--progress),var(--color-fill-lane)_var(--progress))] " +
  "[&::-webkit-slider-thumb]:-mt-1 [&::-webkit-slider-thumb]:size-3 [&::-webkit-slider-thumb]:appearance-none " +
  "[&::-webkit-slider-thumb]:rounded-full [&::-webkit-slider-thumb]:border [&::-webkit-slider-thumb]:border-border-emphasis " +
  "[&::-webkit-slider-thumb]:bg-surface-canvas";

/**
 * Play or pause, back 10 s, a seek slider with the elapsed and total time and the speed, for the audio element it
 * sits beside. It stays at the bottom of the pane, even when the meeting is short, and the text fades out behind
 * it. The fade is no wider than the padding of a narrow pane, or the pane would scroll sideways.
 */
export function PlayerBar(props: PlayerBarProps) {
  return (
    <div class="player-dock sticky bottom-0 mx-auto mt-auto w-full max-w-190 before:pointer-events-none before:absolute before:-inset-x-4 before:-top-13 before:-bottom-4 before:bg-[linear-gradient(to_bottom,transparent,var(--color-canvas-veil)_55%,var(--color-surface-canvas))]">
      <section
        class="relative flex h-15 items-center gap-2.5 rounded-pill bg-surface-canvas pr-3 pl-2.5 font-geist-mono text-time shadow-player"
        aria-label={t().player.label}
      >
        <Show
          when={props.playable}
          fallback={<p class="pl-3 font-inter text-base text-text-muted">{t().player.none}</p>}
        >
          <Button
            class="size-10 flex-none px-0!"
            variant="solid"
            aria-label={props.playing ? t().player.pause : t().player.play}
            onClick={props.onToggle}
          >
            <Icon name={props.playing ? "pause" : "play"} size={18} filled />
          </Button>
          <button type="button" class={`${ICON_BUTTON} w-11!`} aria-label={t().player.back} onClick={() => props.onBack()}>
            −10
          </button>
          <span>{paddedClock(props.playedMs)}</span>
          <input
            class={SLIDER}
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
          <span class="text-text-muted">{paddedClock(props.durationMs)}</span>
          <button type="button" class={`${ICON_BUTTON} w-11.5!`} aria-label={t().player.speed} onClick={() => props.onRate()}>
            {speedLabel(props.rate, language() === "fr")}
          </button>
        </Show>
      </section>
    </div>
  );
}
