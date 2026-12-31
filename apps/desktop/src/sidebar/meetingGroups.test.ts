import type { MeetingDto } from "@followgrid/protocol-ts";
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

describe("dayGroups", () => {
  it("puts the meetings of one day under one heading", () => {
    const now = Date.now();
    const list = [meeting("a", now), meeting("b", now), meeting("c", new Date(2020, 0, 5, 9).getTime())];
    const days = groups.dayGroups(list, ({ id }) => ({ id, label: id, detail: "", transcribed: false }));
    expect(days.map((day) => day.rows.map((row) => row.id))).toEqual([["a", "b"], ["c"]]);
    expect(days[0]!.label).toBe("Today");
  });
});
