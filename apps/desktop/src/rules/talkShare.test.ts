import { describe, expect, it } from "vitest";
import type { SegmentDto } from "@followgrid/protocol-ts";
import { talkShare } from "./talkShare";

const seg = (source: "mic" | "system", start_ms: number, end_ms: number): SegmentDto => ({ source, start_ms, end_ms, text: "x" });

describe("talkShare", () => {
  it("rounds the first voice and leaves the rest to the other, so they sum to 100", () => {
    expect(talkShare([seg("mic", 0, 1000), seg("system", 1000, 3000)])).toEqual({ mic: 33, system: 67 });
    expect(talkShare([seg("mic", 0, 410), seg("system", 410, 1000)])).toEqual({ mic: 41, system: 59 });
  });

  it("is 0 / 0 with no speech and 100 / 0 for one voice", () => {
    expect(talkShare([])).toEqual({ mic: 0, system: 0 });
    expect(talkShare([seg("mic", 0, 500)])).toEqual({ mic: 100, system: 0 });
  });
});
