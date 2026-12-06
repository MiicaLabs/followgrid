import circle from "lucide-static/icons/circle.svg?raw";
import mic from "lucide-static/icons/mic.svg?raw";
import monitorSpeaker from "lucide-static/icons/monitor-speaker.svg?raw";
import pause from "lucide-static/icons/pause.svg?raw";
import pencil from "lucide-static/icons/pencil.svg?raw";
import play from "lucide-static/icons/play.svg?raw";
import plus from "lucide-static/icons/plus.svg?raw";
import send from "lucide-static/icons/send.svg?raw";
import square from "lucide-static/icons/square.svg?raw";
import triangleAlert from "lucide-static/icons/triangle-alert.svg?raw";

const ICONS = { circle, mic, "monitor-speaker": monitorSpeaker, pause, pencil, play, plus, send, square, "triangle-alert": triangleAlert } as const;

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
