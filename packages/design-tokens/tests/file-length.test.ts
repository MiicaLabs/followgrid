import { expect, it } from "vitest";

const MAX_LINES = 400;

/** Files still to split. This list only shrinks: a new file never joins it. */
const TO_SPLIT = [
  "apps/desktop/src/gallery/Gallery.tsx",
  "apps/desktop/src/gallery/gallery.css",
  "apps/desktop/src/locales/en.ts",
  "apps/desktop/src/locales/fr.ts",
  "apps/desktop/src/main/App.tsx",
  "apps/desktop/src/meeting/MeetingDetail.tsx",
];

const sources: Record<string, string> = import.meta.glob(
  [
    "./{apps/desktop,packages/*}/{*,src/**/*,tests/**/*}.{ts,tsx,css}",
    "!./packages/protocol-ts/src/generated/**",
  ],
  { query: "?raw", import: "default", eager: true, base: "../../../" },
);

it("keeps every UI file at 400 lines or less", () => {
  // Empty inputs would pass silently.
  expect(Object.keys(sources).filter((path) => path.startsWith("./packages/")).length).toBeGreaterThan(5);
  expect(sources["./apps/desktop/src/styles.css"]).toContain("@import");
  const long = Object.entries(sources).filter(([, source]) => source.trimEnd().split("\n").length > MAX_LINES);
  expect(long.map(([path]) => path.slice(2)).sort()).toEqual(TO_SPLIT);
});
