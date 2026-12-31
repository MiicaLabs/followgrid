import audioLines from "lucide-static/icons/audio-lines.svg?raw";
import check from "lucide-static/icons/check.svg?raw";
import circleAlert from "lucide-static/icons/circle-alert.svg?raw";
import ellipsis from "lucide-static/icons/ellipsis.svg?raw";
import house from "lucide-static/icons/house.svg?raw";
import info from "lucide-static/icons/info.svg?raw";
import loaderCircle from "lucide-static/icons/loader-circle.svg?raw";
import lock from "lucide-static/icons/lock.svg?raw";
import octagonAlert from "lucide-static/icons/octagon-alert.svg?raw";
import panelLeft from "lucide-static/icons/panel-left.svg?raw";
import pause from "lucide-static/icons/pause.svg?raw";
import pencil from "lucide-static/icons/pencil.svg?raw";
import play from "lucide-static/icons/play.svg?raw";
import rotateCcw from "lucide-static/icons/rotate-ccw.svg?raw";
import search from "lucide-static/icons/search.svg?raw";
import share from "lucide-static/icons/share.svg?raw";
import slidersHorizontal from "lucide-static/icons/sliders-horizontal.svg?raw";
import squareCheckBig from "lucide-static/icons/square-check-big.svg?raw";
import textAlignStart from "lucide-static/icons/text-align-start.svg?raw";
import triangleAlert from "lucide-static/icons/triangle-alert.svg?raw";
import x from "lucide-static/icons/x.svg?raw";

export const ICONS = {
  "audio-lines": audioLines,
  check,
  "circle-alert": circleAlert,
  ellipsis,
  house,
  info,
  "loader-circle": loaderCircle,
  lock,
  "octagon-alert": octagonAlert,
  "panel-left": panelLeft,
  pause,
  pencil,
  play,
  "rotate-ccw": rotateCcw,
  search,
  share,
  "sliders-horizontal": slidersHorizontal,
  "square-check-big": squareCheckBig,
  "text-align-start": textAlignStart,
  "triangle-alert": triangleAlert,
  x,
} as const;

export type IconName = keyof typeof ICONS;

export function Glyph(props: { svg: string; size?: number; filled?: boolean }) {
  const size = () => props.size ?? 16;
  return (
    <span
      class={`icon inline-flex flex-none [&_svg]:size-full [&_svg]:stroke-[1.7] ${props.filled ? "[&_svg]:fill-current" : ""}`}
      style={{ width: `${size()}px`, height: `${size()}px` }}
      aria-hidden="true"
      innerHTML={props.svg}
    />
  );
}

/** A Lucide icon by name, or a filled glyph for play and pause. 16 px on controls, 14 beside a state. */
export function Icon(props: { name: IconName; size?: number; filled?: boolean }) {
  return <Glyph svg={ICONS[props.name]} size={props.size} filled={props.filled} />;
}

/** The Followgrid logo: the waveform on a 28 px dark tile. Name it where no text beside it does. */
export function BrandMark(props: { label?: string }) {
  return (
    <span
      class="inline-grid size-7 place-items-center rounded-sm bg-text-primary text-text-inverse"
      role={props.label ? "img" : undefined}
      aria-label={props.label}
      aria-hidden={props.label ? undefined : "true"}
    >
      <Icon name="audio-lines" size={15} />
    </span>
  );
}
