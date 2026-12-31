import type { AudioSourceDto } from "@followgrid/protocol-ts";
import { Meter, MeterIndicator, MeterTrack } from "@ui-sdk/solid/meter";

/** The level of one source, 0 to 100: segments in its colour, the unlit ones grey. */
export function LevelMeter(props: { source: AudioSourceDto; value: number; label: string }) {
  return (
    <Meter class="grid-cols-[minmax(0,16rem)]" value={props.value} aria-label={props.label}>
      <MeterTrack class="col-span-1 h-2 bg-fill-lane mask-[repeating-linear-gradient(to_right,currentcolor_0_6px,transparent_6px_8px)]">
        <MeterIndicator class={props.source === "mic" ? "bg-audio-me" : "bg-audio-system"} />
      </MeterTrack>
    </Meter>
  );
}
