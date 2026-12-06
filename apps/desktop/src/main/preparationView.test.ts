import { describe, expect, it } from "vitest";
import type { PreparationDto } from "@followgrid/protocol-ts";
import { steps, timeLeft, transcribedPercent } from "./preparationView";

const prep = (over: Partial<PreparationDto>): PreparationDto => ({
  stage: "transcribing",
  done_ms: 0,
  total_ms: 100_000,
  eta_ms: null,
  ...over,
});

describe("steps", () => {
  it("runs the transcription with its progress while the others wait", () => {
    expect(steps(prep({ done_ms: 42_000 }))).toEqual([
      { id: "transcription", state: "running", fill: 0.42 },
      { id: "summary", state: "waiting", fill: 0 },
      { id: "indexing", state: "waiting", fill: 0 },
    ]);
  });

  it("marks the transcription done once the summary is written", () => {
    const summarizing = steps(prep({ stage: "summarizing" }));
    expect(summarizing.map((s) => s.state)).toEqual(["done", "running", "waiting"]);
    expect(summarizing[0]?.fill).toBe(1);
    expect(steps(prep({ stage: "indexing" })).map((s) => s.state)).toEqual(["done", "done", "running"]);
  });
});

describe("transcribedPercent", () => {
  it("rounds down and never passes 100 or divides by zero", () => {
    expect(transcribedPercent(prep({ done_ms: 42_900 }))).toBe(42);
    expect(transcribedPercent(prep({ done_ms: 200_000 }))).toBe(100);
    expect(transcribedPercent(prep({ total_ms: 0 }))).toBe(0);
  });
});

describe("timeLeft", () => {
  it("says nothing before a speed is known and after the transcription", () => {
    expect(timeLeft(prep({}))).toBeNull();
    expect(timeLeft(prep({ stage: "summarizing", eta_ms: 5_000 }))).toBeNull();
  });

  it("says almost under a minute and the time from a minute", () => {
    expect(timeLeft(prep({ eta_ms: 59_000 }))).toEqual({ kind: "almost" });
    expect(timeLeft(prep({ eta_ms: 90_000 }))).toEqual({ kind: "left", ms: 90_000 });
  });
});
