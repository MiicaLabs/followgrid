import { Icon } from "../components/Icon";
import { t } from "../i18n";
import { clock, paddedClock } from "../rules/time";

interface CitationProps {
  atMs: number;
  /** What the time points at, for assistive technology. */
  kind: string;
  /** The player is inside this moment. */
  playing?: boolean;
  onSeek: (ms: number) => void;
}

/** A timestamp that moves the player to that moment. */
export function Citation(props: CitationProps) {
  return (
    <button
      type="button"
      class="citation"
      data-playing={props.playing ? "" : undefined}
      aria-label={t().citation.playFrom(clock(props.atMs), t().citation.kinds[props.kind] ?? props.kind)}
      onClick={() => props.onSeek(props.atMs)}
    >
      <Icon name="play" size={12} filled />
      {paddedClock(props.atMs)}
    </button>
  );
}
