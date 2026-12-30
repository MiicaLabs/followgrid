import type { AudioSourceDto, PermissionStatusDto } from "@followgrid/protocol-ts";

/** The part of a key event a shortcut is read from. */
export interface KeyPress {
  metaKey: boolean;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  code: string;
}

const KEY = /^(Key[A-Z]|Digit[0-9]|F[0-9]{1,2}|Space)$/;

/** The accelerator for a key press, or `null` while it is only modifiers or has no ⌘, Ctrl or ⌥. */
export function acceleratorOf(press: KeyPress): string | null {
  if (!KEY.test(press.code) || !(press.metaKey || press.ctrlKey || press.altKey)) return null;
  const key = press.code.replace(/^(Key|Digit)/, "");
  return [
    press.ctrlKey && "Control",
    press.altKey && "Alt",
    press.shiftKey && "Shift",
    press.metaKey && "Super",
    key,
  ]
    .filter(Boolean)
    .join("+");
}

const MAC: Record<string, string> = { Control: "⌃", Ctrl: "⌃", Alt: "⌥", Option: "⌥", Shift: "⇧", Super: "⌘", Cmd: "⌘", Command: "⌘", CmdOrCtrl: "⌘" };
const OTHER: Record<string, string> = { Control: "Ctrl", Ctrl: "Ctrl", CmdOrCtrl: "Ctrl", Alt: "Alt", Option: "Alt", Shift: "Shift", Super: "Win", Cmd: "Win", Command: "Win" };

/** "⌥⌘R" on macOS, "Ctrl+Alt+R" elsewhere, modifiers in the platform's usual order. */
export function shortcutLabel(accelerator: string, mac: boolean): string {
  const names = mac ? MAC : OTHER;
  const order = mac ? ["⌃", "⌥", "⇧", "⌘"] : ["Ctrl", "Alt", "Shift", "Win"];
  const parts = accelerator.split("+");
  const key = parts.pop() ?? "";
  const modifiers = parts.map((part) => names[part] ?? part).sort((a, b) => order.indexOf(a) - order.indexOf(b));
  const shown = key.replace(/^(Key|Digit)/, "").toUpperCase();
  return mac ? [...modifiers, shown].join("") : [...modifiers, shown].join("+");
}

/** Peak above which a stream counts as carrying sound. */
export const SOUND_PEAK = 0.01;

/** True when `source` carries sound while the other stream is quiet: the two are not mixed. */
export function heardAlone(peaks: Record<AudioSourceDto, number>, source: AudioSourceDto): boolean {
  const other = source === "mic" ? "system" : "mic";
  return peaks[source] > SOUND_PEAK && peaks[other] <= SOUND_PEAK;
}

export type CallState = "verified" | "silent" | "denied" | "granted" | "unchecked";

/** What is known about the call's sound. macOS does not say whether it is allowed: only the level test does. */
export function callState(
  status: PermissionStatusDto | undefined,
  heard: Record<AudioSourceDto, boolean>,
  running: boolean,
): CallState {
  if (heard.system) return "verified";
  if (status === "denied") return "denied";
  // Silence proves nothing until the test is over.
  if (heard.mic && !running) return "silent";
  return status === "granted" ? "granted" : "unchecked";
}
