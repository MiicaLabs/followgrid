import { describe, expect, it } from "vitest";
import { minutesLeft } from "./downloadView";

const start = { at_ms: 0, bytes: 100 };

describe("minutesLeft", () => {
  it("says nothing before there is a speed", () => {
    expect(minutesLeft(start, 500, 1000, 1_000)).toBeNull();
    expect(minutesLeft(start, 100, 1000, 10_000)).toBeNull();
  });

  it("rounds up, and never to zero", () => {
    // 300 bytes in a minute, 600 to go.
    expect(minutesLeft(start, 400, 1000, 60_000)).toBe(2);
    expect(minutesLeft(start, 999, 1000, 60_000)).toBe(1);
  });
});
