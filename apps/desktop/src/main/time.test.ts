import { describe, expect, it } from "vitest";
import { fullDate } from "./time";

const noon = (year: number, month: number, day: number) => new Date(year, month - 1, day, 12).getTime();

describe("fullDate", () => {
  it("names the weekday and the month, capitalized, without this year", () => {
    expect(fullDate(noon(2026, 12, 5), noon(2026, 12, 6), "fr")).toBe("Samedi 5 décembre");
  });

  it("adds the year when it is not the current one", () => {
    expect(fullDate(noon(2025, 12, 5), noon(2026, 12, 6), "fr")).toBe("Vendredi 5 décembre 2025");
  });
});
