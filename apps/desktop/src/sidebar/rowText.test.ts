import type { MeetingDto, PreparationDto } from "@followgrid/protocol-ts";
import { beforeAll, describe, expect, it, vi } from "vitest";

// The dictionary module listens to the window and writes the page's language.
vi.stubGlobal("window", { addEventListener: () => undefined });
vi.stubGlobal("document", { documentElement: {} });
vi.stubGlobal("navigator", { language: "en" });
let format: typeof import("../rules/format");
let rowText: typeof import("./rowText");
beforeAll(async () => {
  format = await import("../rules/format");
  rowText = await import("./rowText");
});

const meeting = (over: Partial<MeetingDto>) =>
  ({
    status: "ready",
    started_at_ms: 0,
    ended_at_ms: 18 * 60_000,
    transcript_state: "done",
    summary_state: "done",
    preparation: null,
    ...over,
  }) as MeetingDto;

describe("meetingSubtitle", () => {
  const subtitle = (over: Partial<MeetingDto>, paused = false) =>
    rowText.meetingSubtitle(meeting(over), "none", undefined, paused);

  it("tells a paused call from one being recorded", () => {
    expect(subtitle({ status: "recording" })).toBe("in progress");
    expect(subtitle({ status: "recording" }, true)).toBe("paused");
    expect(format.meetingMeta(meeting({ status: "recording" }), true)).toContain("paused");
  });

  it("says what went wrong", () => {
    expect(subtitle({ status: "failed" })).toBe("18 min · interrupted");
    expect(subtitle({ transcript_state: "failed", summary_state: "empty" })).toBe("18 min · transcription failed");
    expect(subtitle({ summary_state: "failed" })).toBe("18 min · summary failed");
  });

  it("keeps the preparation short", () => {
    const preparation = { stage: "transcribing", done_ms: 42, total_ms: 100, eta_ms: 90_000 } as PreparationDto;
    expect(subtitle({ status: "preparing", preparation })).toBe("Transcribing · 42 %");
  });
});
