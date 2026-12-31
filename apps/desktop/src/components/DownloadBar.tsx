/** A full-width progress bar; `waiting` shimmers while the size of the work is not known yet. */
export function DownloadBar(props: { percent: number; label: string; waiting?: boolean }) {
  return (
    <div
      class="download-bar"
      role="progressbar"
      aria-label={props.label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={props.percent}
      data-waiting={props.waiting ? "true" : undefined}
    >
      <span style={{ width: `${props.percent}%` }} />
    </div>
  );
}
