import type { MeetingDto, SearchHitDto } from "@followgrid/protocol-ts";
import { beforeAll, describe, expect, it, vi } from "vitest";

// The dictionary module listens to the window and writes the page's language.
vi.stubGlobal("window", { addEventListener: () => undefined });
vi.stubGlobal("document", { documentElement: {} });
vi.stubGlobal("navigator", { language: "en" });
let rows: typeof import("./foundRows");
beforeAll(async () => {
  rows = await import("./foundRows");
});

const start = new Date(2020, 0, 5, 9, 3).getTime();
const meeting = (id: string, title = id) => ({ id, title, started_at_ms: start }) as MeetingDto;
const hit = (meeting_id: string, title: string, source_type = "transcript") =>
  ({ meeting_id, title, snippet: "a [word]", source_type, timestamp_ms: 4000 }) as SearchHitDto;
const found = (hits: SearchHitDto[], recent: MeetingDto[] = []) => rows.foundRows({ query: "word", hits }, recent);

describe("foundRows", () => {
  it("keeps one row per meeting, on its best passage", () => {
    expect(found([hit("a", "First"), hit("a", "First", "note"), hit("b", "Second")]).map((row) => row.title)).toEqual([
      "First",
      "Second",
    ]);
    expect(found([])).toEqual([]);
  });

  it("points at the passage only when the words were spoken", () => {
    expect(found([hit("a", "First"), hit("b", "Second", "semantic")]).map((row) => row.atMs)).toEqual([4000, 4000]);
    expect(found([hit("a", "First", "note"), hit("b", "Second", "title")]).map((row) => row.atMs)).toEqual([null, null]);
  });

  it("dates a default title and a meeting found by its title when it is recent", () => {
    expect(found([hit("a", "Meeting 1/5/2020, 9:03:00 AM")], [meeting("a")])[0]!.title).toContain("2020");
    expect(found([hit("a", "Word", "title")], [meeting("a")])[0]!.detail).toContain("2020");
    expect(found([hit("a", "Word", "title")])[0]!.detail).toContainEqual({ text: "word", match: true });
  });
});

describe("latestRows", () => {
  it("lists the four latest meetings, with their dates", () => {
    const latest = rows.latestRows(["a", "b", "c", "d", "e"].map((id) => meeting(id)));
    expect(latest.map((row) => row.id)).toEqual(["a", "b", "c", "d"]);
    expect(latest[0]!.detail).toContain("2020");
  });
});
