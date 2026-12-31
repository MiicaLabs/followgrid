import { For, Show } from "solid-js";
import type { AudioSourceDto } from "@followgrid/protocol-ts";
import { Meter } from "@ui-sdk/solid/meter";
import { t } from "../i18n";

/** The heights of the bars, in percent: a drawing of sound. How many are lit gives the level. */
const HEIGHTS = [30, 48, 70, 40, 86, 62, 95, 54, 74, 38, 60, 46, 82, 50, 34, 66, 44, 28, 52, 36, 24, 40, 20, 16];
const LIT = { mic: "bg-audio-me", system: "bg-audio-system" };

/** What one source of the call carries now, 0 to 100. */
export function LevelBars(props: { source: AudioSourceDto; level: number; heard: boolean }) {
  const name = () => t().permissions[props.source];
  const lit = () => Math.ceil((props.level / 100) * HEIGHTS.length);
  return (
    <div class="flex min-w-0 flex-col gap-2">
      <p class="flex justify-between gap-2 text-meta">
        {name()}
        <Show when={props.heard}>
          <span class="text-text-muted">{t().meeting.heard}</span>
        </Show>
      </p>
      <Meter class="flex! h-12.5 items-end gap-1!" value={props.level} aria-label={name()}>
        <For each={HEIGHTS}>
          {(height, index) => (
            <span
              class={`min-w-0 flex-1 rounded-swatch ${index() < lit() ? LIT[props.source] : "bg-fill-lane"}`}
              style={{ height: `${height}%` }}
            />
          )}
        </For>
      </Meter>
    </div>
  );
}
