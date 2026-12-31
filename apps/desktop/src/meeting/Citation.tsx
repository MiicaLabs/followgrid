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
      class={`inline-flex h-6.5 cursor-pointer items-center gap-1 rounded-pill border-0 pr-2.5 pl-2 font-geist-mono text-time ${
        props.playing
          ? "bg-text-primary text-text-inverse focus-visible:outline-offset-0 focus-visible:outline-border-control"
          : "bg-surface-sunken text-text-muted hover:bg-text-primary hover:text-text-inverse"
      }`}
      aria-label={t().citation.playFrom(clock(props.atMs), t().citation.kinds[props.kind] ?? props.kind)}
      onClick={() => props.onSeek(props.atMs)}
    >
      <Icon name="play" size={12} filled />
      {paddedClock(props.atMs)}
    </button>
  );
}
