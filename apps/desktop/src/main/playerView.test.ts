import { describe, expect, it } from "vitest";
import { nextSpeed, playerClock, rewound, spaceTogglesPlay, speedLabel } from "./playerView";

describe("speed", () => {
  it("cycles 1×, 1,5×, 2× and back", () => {
    expect(nextSpeed(1)).toBe(1.5);
    expect(nextSpeed(1.5)).toBe(2);
    expect(nextSpeed(2)).toBe(1);
    expect(nextSpeed(0.75)).toBe(1);
  });

  it("writes the decimal as the language does", () => {
    expect(speedLabel(1.5, true)).toBe("1,5×");
    expect(speedLabel(1.5, false)).toBe("1.5×");
    expect(speedLabel(2, true)).toBe("2×");
  });
});

describe("rewound", () => {
  it("goes back 10 seconds and stops at the start", () => {
    expect(rewound(72_000)).toBe(62_000);
    expect(rewound(4_000)).toBe(0);
  });
});

describe("spaceTogglesPlay", () => {
  const target = (tag: string, editable = false, role: string | null = null) => ({ tag, editable, role });

  it("plays from the page and from plain content", () => {
    expect(spaceTogglesPlay(target("BODY"))).toBe(true);
    expect(spaceTogglesPlay(target("DIV"))).toBe(true);
  });

  it("leaves text fields, editors, buttons and sliders their own space", () => {
    expect(spaceTogglesPlay(target("INPUT"))).toBe(false);
    expect(spaceTogglesPlay(target("TEXTAREA"))).toBe(false);
    expect(spaceTogglesPlay(target("DIV", true))).toBe(false);
    expect(spaceTogglesPlay(target("BUTTON"))).toBe(false);
    expect(spaceTogglesPlay(target("DIV", false, "tab"))).toBe(false);
  });
});

describe("playerClock", () => {
  it("pads the minutes and adds hours when there are some", () => {
    expect(playerClock(252_000)).toBe("04:12");
    expect(playerClock(1_082_000)).toBe("18:02");
    expect(playerClock(3_725_000)).toBe("1:02:05");
    expect(playerClock(-5)).toBe("00:00");
  });
});
