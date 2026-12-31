import { beforeAll, describe, expect, it, vi } from "vitest";

// The dictionary module listens to the window and writes the page's language.
vi.stubGlobal("window", { addEventListener: () => undefined });
vi.stubGlobal("document", { documentElement: {} });
vi.stubGlobal("navigator", { language: "en" });
let format: typeof import("./format");
beforeAll(async () => {
  format = await import("./format");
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
