const SHIMMER =
  "bg-linear-to-r from-transparent via-surface-canvas/45 to-transparent bg-size-[200%_100%] motion-safe:animate-shimmer";

/** A full-width progress bar; `waiting` shimmers while the size of the work is not known yet. */
export function DownloadBar(props: { percent: number; label: string; waiting?: boolean }) {
  return (
    <div
      class="h-1.5 w-full overflow-hidden rounded-pill bg-fill-lane"
      role="progressbar"
      aria-label={props.label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={props.percent}
    >
      <span
        class={`block h-full rounded-pill bg-text-primary transition-[width] duration-300 ease-[ease] motion-reduce:transition-none ${
          props.waiting ? SHIMMER : ""
        }`}
        style={{ width: `${props.percent}%` }}
      />
    </div>
  );
}
