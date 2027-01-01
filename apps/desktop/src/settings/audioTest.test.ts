import { describe, expect, it } from "vitest";
import { callState, heardAlone } from "./audioTest";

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
