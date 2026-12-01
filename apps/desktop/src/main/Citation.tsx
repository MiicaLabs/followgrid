import { clock } from "./time";

interface CitationProps {
  atMs: number;
  /** What the time points at, for assistive technology. */
  kind: string;
  onSeek: (ms: number) => void;
}

/** A timestamp that moves the player to that moment. */
export function Citation(props: CitationProps) {
  return (
    <button
      type="button"
      class="citation"
      aria-label={`Play from ${clock(props.atMs)} (${props.kind})`}
      onClick={() => props.onSeek(props.atMs)}
    >
      {clock(props.atMs)}
    </button>
  );
}
