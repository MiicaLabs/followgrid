import { createSignal } from "solid-js";

export const SPEEDS = [1, 1.5, 2] as const;
export const BACK_MS = 10_000;

/** The speed after this one, wrapping back to 1×. */
export const nextSpeed = (rate: number): number => SPEEDS[(SPEEDS.findIndex((speed) => speed === rate) + 1) % SPEEDS.length] ?? 1;

/** "1×", "1,5×" with a comma for a language that writes one. */
export const speedLabel = (rate: number, comma: boolean): string => `${comma ? String(rate).replace(".", ",") : rate}×`;

/** `mm:ss`, or `h:mm:ss` from an hour on: the bar's times keep one width as they run. */
export function playerClock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const seconds = String(total % 60).padStart(2, "0");
  const hours = Math.floor(total / 3600);
  const minutes = String(Math.floor(total / 60) % 60).padStart(2, "0");
  return hours > 0 ? `${hours}:${minutes}:${seconds}` : `${minutes}:${seconds}`;
}

export const rewound = (ms: number): number => Math.max(0, ms - BACK_MS);

// Kept for the session, across meetings.
const [rate, setRate] = createSignal(1);
export { rate, setRate };

/** What Space acts on when it is pressed. */
export interface KeyTarget {
  tag: string;
  editable: boolean;
  role: string | null;
}

const OWN_SPACE = new Set(["input", "textarea", "select", "button", "a", "summary"]);
const OWN_SPACE_ROLES = new Set(["slider", "tab", "menuitem", "button", "checkbox", "switch", "radio", "option", "textbox"]);

/** Space plays or pauses unless the focused element already uses it: a text field, a button, a slider. */
export function spaceTogglesPlay(target: KeyTarget): boolean {
  if (target.editable || OWN_SPACE.has(target.tag.toLowerCase())) return false;
  return target.role === null || !OWN_SPACE_ROLES.has(target.role);
}
