import circle from "lucide-static/icons/circle.svg?raw";
import ellipsis from "lucide-static/icons/ellipsis.svg?raw";
import listChecks from "lucide-static/icons/list-checks.svg?raw";
import mic from "lucide-static/icons/mic.svg?raw";
import monitorSpeaker from "lucide-static/icons/monitor-speaker.svg?raw";
import panelLeft from "lucide-static/icons/panel-left.svg?raw";
import pause from "lucide-static/icons/pause.svg?raw";
import pencil from "lucide-static/icons/pencil.svg?raw";
import play from "lucide-static/icons/play.svg?raw";
import plus from "lucide-static/icons/plus.svg?raw";
import search from "lucide-static/icons/search.svg?raw";
import send from "lucide-static/icons/send.svg?raw";
import settings from "lucide-static/icons/settings.svg?raw";
import shieldCheck from "lucide-static/icons/shield-check.svg?raw";
import square from "lucide-static/icons/square.svg?raw";
import triangleAlert from "lucide-static/icons/triangle-alert.svg?raw";

const ICONS = {
  circle,
  ellipsis,
  "list-checks": listChecks,
  mic,
  "monitor-speaker": monitorSpeaker,
  "panel-left": panelLeft,
  pause,
  pencil,
  play,
  plus,
  search,
  send,
  settings,
  "shield-check": shieldCheck,
  square,
  "triangle-alert": triangleAlert,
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
