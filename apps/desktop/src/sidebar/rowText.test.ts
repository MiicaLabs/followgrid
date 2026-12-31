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
    title: "Weekly sync",
    started_at_ms: 0,
    ended_at_ms: 18 * 60_000,
    transcript_state: "done",
    summary_state: "done",
    preparation: null,
    ...over,
  }) as MeetingDto;

describe("rowText", () => {
  // Without the time it starts with.
  const subtitle = (over: Partial<MeetingDto>, paused = false) =>
    rowText.rowText(meeting(over), "none", undefined, paused).detail.split(" · ").slice(1).join(" · ");

  it("tells a paused call from one being recorded", () => {
    expect(subtitle({ status: "recording" })).toBe("in progress");
    expect(subtitle({ status: "recording" }, true)).toBe("paused");
    expect(format.meetingMeta(meeting({ status: "recording" }), true)).toContain("paused");
  });

  it("gives the time beside a title, unless the title is the time", () => {
    const parts = (title: string) => format.meetingMeta(meeting({ title })).split(" · ").length;
    expect(parts("Weekly sync")).toBe(parts("Meeting 1/5/2020, 9:03:00 AM") + 1);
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

  it("gives the time once, in an untitled meeting's title or before its length", () => {
    const start = new Date(2020, 0, 5, 9, 3).getTime();
    const time = format.startTime({ started_at_ms: start });
    const row = (title: string) =>
      rowText.rowText(meeting({ title, started_at_ms: start, ended_at_ms: start + 60_000 }), "none", undefined);
    expect(row("Weekly sync")).toEqual({ label: "Weekly sync", detail: `${time} · 1 min` });
    expect(row("Meeting 1/5/2020, 9:03:00 AM")).toEqual({ label: `Meeting at ${time}`, detail: "1 min" });
  });

  it("names the decisions, or the actions when there are none", () => {
    const detail = (decisions: number, actions: number) =>
      rowText.rowText(meeting({}), "counts", { summary: null, decisions, actions, waiting: 0 }).detail;
    expect(detail(2, 3)).toMatch(/2 decisions$/);
    expect(detail(0, 3)).toMatch(/3 actions$/);
  });
});

describe("groupLabel", () => {
  it("names today and yesterday, and dates the other days in full", () => {
    const now = new Date(2026, 11, 5, 12).getTime();
    const ago = (days: number) => rowText.groupLabel(new Date(2026, 11, 5 - days, 9).getTime(), now);
    expect([ago(0), ago(1)]).toEqual(["Today", "Yesterday"]);
    expect(ago(2)).toMatch(/Thursday.*3/);
  });
});
