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

/** The keys as they are written on the keyboard, modifiers in the platform's usual order. */
export function shortcutKeys(accelerator: string, mac: boolean): string[] {
  const names = mac ? MAC : OTHER;
  const order = mac ? ["⌃", "⌥", "⇧", "⌘"] : ["Ctrl", "Alt", "Shift", "Win"];
  const parts = accelerator.split("+");
  const key = parts.pop() ?? "";
  const modifiers = parts.map((part) => names[part] ?? part).sort((a, b) => order.indexOf(a) - order.indexOf(b));
  const shown = key.replace(/^(Key|Digit)/, "").toUpperCase();
  return [...modifiers, shown];
}

/** "⌥⌘R" on macOS, "Ctrl+Alt+R" elsewhere. */
export const shortcutLabel = (accelerator: string, mac: boolean): string =>
  shortcutKeys(accelerator, mac).join(mac ? "" : "+");
