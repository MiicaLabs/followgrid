import copy from "lucide-static/icons/copy.svg?raw";
import download from "lucide-static/icons/download.svg?raw";
import info from "lucide-static/icons/info.svg?raw";
import list from "lucide-static/icons/list.svg?raw";
import mail from "lucide-static/icons/mail.svg?raw";
import mic from "lucide-static/icons/mic.svg?raw";
import plus from "lucide-static/icons/plus.svg?raw";
import share from "lucide-static/icons/share.svg?raw";
import shieldCheck from "lucide-static/icons/shield-check.svg?raw";
import slidersHorizontal from "lucide-static/icons/sliders-horizontal.svg?raw";
import sparkles from "lucide-static/icons/sparkles.svg?raw";
import trash2 from "lucide-static/icons/trash-2.svg?raw";
import volume2 from "lucide-static/icons/volume-2.svg?raw";
import { Glyph, ICONS } from "../components/Icon";

/** The app's icons plus the ones it dropped, for the "Avant" sides and the proposals. */
const ALL = {
  ...ICONS,
  copy,
  download,
  info,
  list,
  mail,
  mic,
  plus,
  share,
  "shield-check": shieldCheck,
  "sliders-horizontal": slidersHorizontal,
  sparkles,
  "trash-2": trash2,
  "volume-2": volume2,
} as const;

export type IconName = keyof typeof ALL;

export function Icon(props: { name: IconName; size?: number; filled?: boolean }) {
  return <Glyph svg={ALL[props.name]} size={props.size} filled={props.filled} />;
}
