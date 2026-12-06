import circle from "lucide-static/icons/circle.svg?raw";
import copy from "lucide-static/icons/copy.svg?raw";
import download from "lucide-static/icons/download.svg?raw";
import ellipsis from "lucide-static/icons/ellipsis.svg?raw";
import flag from "lucide-static/icons/flag.svg?raw";
import lock from "lucide-static/icons/lock.svg?raw";
import mic from "lucide-static/icons/mic.svg?raw";
import monitorSpeaker from "lucide-static/icons/monitor-speaker.svg?raw";
import panelLeft from "lucide-static/icons/panel-left.svg?raw";
import pause from "lucide-static/icons/pause.svg?raw";
import pencil from "lucide-static/icons/pencil.svg?raw";
import play from "lucide-static/icons/play.svg?raw";
import plus from "lucide-static/icons/plus.svg?raw";
import search from "lucide-static/icons/search.svg?raw";
import send from "lucide-static/icons/send.svg?raw";
import share from "lucide-static/icons/share.svg?raw";
import shieldCheck from "lucide-static/icons/shield-check.svg?raw";
import slidersHorizontal from "lucide-static/icons/sliders-horizontal.svg?raw";
import sparkles from "lucide-static/icons/sparkles.svg?raw";
import square from "lucide-static/icons/square.svg?raw";
import squareCheck from "lucide-static/icons/square-check.svg?raw";
import triangleAlert from "lucide-static/icons/triangle-alert.svg?raw";
import x from "lucide-static/icons/x.svg?raw";

const ICONS = {
  circle,
  copy,
  download,
  ellipsis,
  flag,
  lock,
  mic,
  "monitor-speaker": monitorSpeaker,
  "panel-left": panelLeft,
  pause,
  pencil,
  play,
  plus,
  search,
  send,
  share,
  "shield-check": shieldCheck,
  "sliders-horizontal": slidersHorizontal,
  sparkles,
  square,
  "square-check": squareCheck,
  "triangle-alert": triangleAlert,
  x,
} as const;

export type IconName = keyof typeof ICONS;

/** A Lucide icon by name: stroke 1.5 (1.25 at 12 px), or a filled glyph for play, pause and stop. */
export function Icon(props: { name: IconName; size?: number; filled?: boolean }) {
  const size = () => props.size ?? 16;
  return (
    <span
      class="icon"
      data-filled={props.filled ? "" : undefined}
      data-small={size() <= 12 ? "" : undefined}
      style={{ width: `${size()}px`, height: `${size()}px` }}
      aria-hidden="true"
      innerHTML={ICONS[props.name]}
    />
  );
}
