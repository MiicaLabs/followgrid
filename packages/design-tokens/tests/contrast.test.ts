import { describe, expect, it } from "vitest";
import app from "../../../apps/desktop/src/styles.css?raw";
import website from "../src/tokens.css?raw";

// WCAG 2.x: 4.5:1 for body text, 3:1 for control edges, focus rings and graphics.
const TEXT = 4.5;
const NON_TEXT = 3;

const WEBSITE_PAIRS: [fg: string, bg: string, min: number][] = [
  ["ink", "eggshell", TEXT],
  ["ink", "warm-taupe", TEXT],
  ["ink", "stone", TEXT],
  ["graphite", "eggshell", TEXT],
  ["graphite", "warm-taupe", TEXT],
  ["graphite", "stone", TEXT],
  ["smoke", "eggshell", TEXT],
  ["smoke-strong", "eggshell", TEXT],
  ["smoke-strong", "warm-taupe", TEXT],
  ["danger", "eggshell", TEXT],
  ["danger", "warm-taupe", TEXT],
  ["success", "eggshell", TEXT],
  ["success", "warm-taupe", TEXT],
  ["warning", "eggshell", TEXT],
  ["warning", "warm-taupe", TEXT],
  ["control-edge", "eggshell", NON_TEXT],
  ["control-edge", "warm-taupe", NON_TEXT],
  ["ember-orange", "eggshell", NON_TEXT],
  ["violet-spark", "eggshell", NON_TEXT],
];

function colours(css: string): Map<string, string> {
  const hex = new Map([...css.matchAll(/--color-([a-z-]+):\s*(#[0-9a-f]{6})\b/g)].map((m) => [m[1]!, m[2]!]));
  // An alias such as --color-violet-spark: var(--color-audio-me) takes the value it points to.
  for (const m of css.matchAll(/--color-([a-z-]+):\s*var\(--color-([a-z-]+)\)/g)) hex.set(m[1]!, hex.get(m[2]!)!);
  return hex;
}

function luminance(hex: string): number {
  const [r, g, b] = [1, 3, 5].map((i) => {
    const c = Number.parseInt(hex.slice(i, i + 2), 16) / 255;
    return c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4;
  });
  return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
}

function ratio(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi! + 0.05) / (lo! + 0.05);
}

const APP_PAIRS: [fg: string, bg: string, min: number][] = [
  ...["surface-canvas", "surface-sidebar", "surface-sunken"].flatMap((bg): [string, string, number][] => [
    ["text-primary", bg, TEXT],
    ["text-secondary", bg, TEXT],
    ["text-muted", bg, TEXT],
  ]),
  ["text-primary", "fill-lane", TEXT],
  ["text-secondary", "fill-lane", TEXT],
  // Both sit on the canvas, and on the taupe of a card or a voice lane.
  ...["surface-canvas", "surface-sunken"].flatMap((bg): [string, string, number][] => [
    ["border-control", bg, NON_TEXT],
    ["fill-track", bg, NON_TEXT],
    ["audio-me", bg, NON_TEXT],
    ["audio-system", bg, NON_TEXT],
  ]),
  ["text-inverse", "text-primary", TEXT],
  ["text-inverse", "primary-hover", TEXT],
  ["text-inverse", "danger", TEXT],
  ["text-inverse", "danger-hover", TEXT],
];

describe.each([
  ["website", colours(website), WEBSITE_PAIRS],
  ["app", colours(app), APP_PAIRS],
] as const)("%s contrast", (_, theme, pairs) => {
  it.each(pairs)("%s on %s reaches %s:1", (fg, bg, min) => {
    const [a, b] = [theme.get(fg), theme.get(bg)];
    expect(a, `--color-${fg}`).toBeDefined();
    expect(b, `--color-${bg}`).toBeDefined();
    expect(ratio(a!, b!)).toBeGreaterThanOrEqual(min);
  });
});

it("gives the shared tokens one value in the app and on the website", () => {
  const values = (css: string) =>
    new Map(
      [...css.matchAll(/(?<![\w-])(--[\w-]+):\s*([^;]+);/g)].map((m) => [m[1]!, m[2]!.replace(/\s+/g, " ").replace(/'/g, '"')]),
    );
  const shared = values(website.split("/* ---------- ").find((group) => group.startsWith("Shared")) ?? "");
  const both = [...shared].filter(([name]) => values(app).has(name));
  expect(both.length).toBeGreaterThan(5);
  expect(both).toEqual(both.map(([name]) => [name, values(app).get(name)]));
});
