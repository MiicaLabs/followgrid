import { Switch as UiSwitch, SwitchThumb } from "@ui-sdk/solid/switch";
import type { ComponentProps } from "@solidjs/web";
import { styled } from "./styled";

const Track = styled(
  UiSwitch,
  "h-6.25 w-10.5 cursor-default border-0 bg-fill-track p-0.75 select-none focus-visible:outline-offset-0 " +
    "data-checked:bg-text-primary data-checked:focus-visible:outline-border-control data-disabled:opacity-(--opacity-disabled) " +
    "forced-colors:outline forced-colors:outline-[CanvasText] forced-colors:data-checked:bg-[Highlight]",
);

/** On or off, at once. 42 x 25 with a 19 px knob; the off track reads 3:1. */
export function Switch(props: Omit<ComponentProps<typeof Track>, "children" | "class">) {
  return (
    <Track {...props}>
      <SwitchThumb class="size-4.75 bg-surface-canvas data-checked:bg-surface-canvas forced-colors:bg-[CanvasText] forced-colors:data-checked:bg-[HighlightText]" />
    </Track>
  );
}
