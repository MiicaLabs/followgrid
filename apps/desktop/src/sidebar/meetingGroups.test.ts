import type { MeetingDto, SearchHitDto } from "@followgrid/protocol-ts";
import { beforeAll, describe, expect, it, vi } from "vitest";

// The dictionary module listens to the window and writes the page's language.
vi.stubGlobal("window", { addEventListener: () => undefined });
vi.stubGlobal("document", { documentElement: {} });
vi.stubGlobal("navigator", { language: "en" });
let groups: typeof import("./meetingGroups");
beforeAll(async () => {
  groups = await import("./meetingGroups");
});

const meeting = (id: string, started_at_ms: number) => ({ id, started_at_ms }) as MeetingDto;
const hit = (meeting_id: string, title: string) =>
  ({ meeting_id, title, snippet: "a [word]", source_type: "segment" }) as unknown as SearchHitDto;

describe("dayGroups", () => {
  it("puts the meetings of one day under one heading", () => {
    const now = Date.now();
    const list = [meeting("a", now), meeting("b", now), meeting("c", new Date(2020, 0, 5, 9).getTime())];
    const days = groups.dayGroups(list, ({ id }) => ({ id, label: id, detail: "" }));
    expect(days.map((day) => day.rows.map((row) => row.id))).toEqual([["a", "b"], ["c"]]);
    expect(days[0]!.label).toBe("Today");
  });
});

describe("resultGroups", () => {
  it("keeps one row per meeting, without a heading", () => {
    const results = { query: "word", hits: [hit("a", "First"), hit("a", "First"), hit("b", "Second")] };
    const [found, ...others] = groups.resultGroups(results, []);
    expect(others).toEqual([]);
    expect(found!.label).toBeNull();
    expect(found!.rows.map((row) => row.label)).toEqual(["First", "Second"]);
  });

  it("dates a default title when the meeting is recent", () => {
    const start = new Date(2020, 0, 5, 9, 3).getTime();
    const results = { query: "word", hits: [hit("a", "Meeting 1/5/2020, 9:03:00 AM")] };
    expect(groups.resultGroups(results, [meeting("a", start)])[0]!.rows[0]!.label).toContain("2020");
  });

  it("is empty when nothing was found", () => {
    expect(groups.resultGroups({ query: "word", hits: [] }, [])).toEqual([]);
    expect(groups.resultGroups(null, [])).toEqual([]);
  });
});
