import { describe, expect, it } from "vitest";
import { acceleratorOf, shortcutLabel } from "./shortcut";

const press = (code: string, mods: Partial<Record<"metaKey" | "ctrlKey" | "altKey" | "shiftKey", boolean>> = {}) => ({
  metaKey: false,
  ctrlKey: false,
  altKey: false,
  shiftKey: false,
  code,
  ...mods,
});

describe("acceleratorOf", () => {
  it("reads modifiers and the key", () => {
    expect(acceleratorOf(press("KeyR", { metaKey: true, altKey: true }))).toBe("Alt+Super+R");
    expect(acceleratorOf(press("Digit5", { ctrlKey: true, shiftKey: true }))).toBe("Control+Shift+5");
  });

  it("waits while only modifiers are down or none of ⌘, Ctrl, ⌥ is", () => {
    expect(acceleratorOf(press("MetaLeft", { metaKey: true }))).toBeNull();
    expect(acceleratorOf(press("KeyR", { shiftKey: true }))).toBeNull();
    expect(acceleratorOf(press("KeyR"))).toBeNull();
  });
});

describe("shortcutLabel", () => {
  it("uses symbols on macOS and words elsewhere", () => {
    expect(shortcutLabel("CmdOrCtrl+Alt+R", true)).toBe("⌥⌘R");
    expect(shortcutLabel("Alt+Super+R", true)).toBe("⌥⌘R");
    expect(shortcutLabel("CmdOrCtrl+Alt+R", false)).toBe("Ctrl+Alt+R");
    expect(shortcutLabel("Control+Shift+5", false)).toBe("Ctrl+Shift+5");
  });
});
