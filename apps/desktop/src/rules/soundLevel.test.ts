import { expect, it } from "vitest";
import { carriesSound, toPercent } from "./soundLevel";

it("keeps a peak inside the meter", () => {
  expect([-0.1, 0, 0.456, 1, 1.7].map(toPercent)).toEqual([0, 0, 46, 100, 100]);
});

it("does not take a faint noise for sound", () => {
  expect(carriesSound(0.01)).toBe(false);
  expect(carriesSound(0.02)).toBe(true);
});
