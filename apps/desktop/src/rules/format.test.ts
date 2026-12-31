import type { MeetingDto, PreparationDto } from "@followgrid/protocol-ts";
import { beforeAll, describe, expect, it, vi } from "vitest";

// The dictionary module listens to the window and writes the page's language.
vi.stubGlobal("window", { addEventListener: () => undefined });
vi.stubGlobal("document", { documentElement: {} });
vi.stubGlobal("navigator", { language: "en" });
let format: typeof import("./format");
beforeAll(async () => {
  format = await import("./format");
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
    format.meetingSubtitle(meeting(over), "none", undefined, paused);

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

describe("displayTitle", () => {
  it("shortens both default forms, whatever the language shown", () => {
    for (const title of [
      "Réunion du 30/12/2026 21:31:52",
      "Réunion du 30/12/2026 à 21:31:52",
      "Meeting 12/30/2026, 9:31:52 PM",
      "Meeting 1/5/2026, 9:03:07\u202fAM",
    ]) {
      expect(format.displayTitle(title), title).toBe("Meeting");
    }
  });

  it("shortens what the app writes itself", () => {
    expect(format.displayTitle(format.defaultMeetingTitle())).toBe("Meeting");
  });

  it("shows a suggested or typed title as stored", () => {
    for (const title of [
      "Release planning",
      "Meeting with Sam",
      "Meeting 12/30/2026, 9:31:52 PM with Sam",
      "Notes: Réunion du 30/12/2026 21:31:52",
      "Réunion du 30/12/2026",
    ]) {
      expect(format.displayTitle(title, 0)).toBe(title);
    }
  });

  it("keeps a date where none stands next to the title", () => {
    const start = new Date(2020, 0, 5, 9, 3).getTime();
    expect(format.displayTitle("Meeting 1/5/2020, 9:03:00 AM", start)).toBe(
      `Meeting · ${format.dayLabel(start)} ${format.startTime({ started_at_ms: start })}`,
    );
  });
});
