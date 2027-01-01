import { describe, expect, it } from "vitest";
import { fullDate, paddedClock } from "./time";

const noon = (year: number, month: number, day: number) => new Date(year, month - 1, day, 12).getTime();

describe("fullDate", () => {
  it("names the weekday and the month, capitalized, without this year", () => {
    expect(fullDate(noon(2026, 12, 5), noon(2026, 12, 6), "fr")).toBe("Samedi 5 décembre");
  });

  it("adds the year when it is not the current one", () => {
    expect(fullDate(noon(2025, 12, 5), noon(2026, 12, 6), "fr")).toBe("Vendredi 5 décembre 2025");
  });
});

describe("paddedClock", () => {
  it("pads the minutes and adds hours when there are some", () => {
    expect(paddedClock(252_000)).toBe("04:12");
    expect(paddedClock(1_082_000)).toBe("18:02");
    expect(paddedClock(3_725_000)).toBe("1:02:05");
    expect(paddedClock(-5)).toBe("00:00");
  });
});
