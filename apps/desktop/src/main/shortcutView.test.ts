import { describe, expect, it } from "vitest";
import { acceleratorOf, callState, heardAlone, shortcutLabel } from "./shortcutView";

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

describe("heardAlone", () => {
  it("counts a source only while the other is quiet", () => {
    expect(heardAlone({ mic: 0.2, system: 0 }, "mic")).toBe(true);
    expect(heardAlone({ mic: 0.2, system: 0.3 }, "mic")).toBe(false);
    expect(heardAlone({ mic: 0, system: 0.3 }, "system")).toBe(true);
  });
});

describe("callState", () => {
  const nothing = { mic: false, system: false };
  const micOnly = { mic: true, system: false };

  it("claims nothing about the call before a test is over", () => {
    expect(callState("not_determined", nothing, false)).toBe("unchecked");
    expect(callState("not_determined", micOnly, true)).toBe("unchecked");
    expect(callState(undefined, nothing, false)).toBe("unchecked");
  });

  it("reports what a test heard", () => {
    expect(callState("not_determined", { mic: true, system: true }, false)).toBe("verified");
    expect(callState("not_determined", micOnly, false)).toBe("silent");
    expect(callState("granted", micOnly, false)).toBe("silent");
  });

  it("keeps what the system does say", () => {
    expect(callState("denied", micOnly, false)).toBe("denied");
    expect(callState("granted", nothing, false)).toBe("granted");
  });
});
