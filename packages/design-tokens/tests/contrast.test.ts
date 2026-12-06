import { describe, expect, it } from "vitest";
import dark from "../src/dark.css?raw";
import light from "../src/tokens.css?raw";

// WCAG 2.x: 4.5:1 for body text, 3:1 for control edges, focus rings and graphics.
const TEXT = 4.5;
const NON_TEXT = 3;

const PAIRS: [fg: string, bg: string, min: number][] = [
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

const lightTheme = colours(light);
const themes = { light: lightTheme, dark: new Map([...lightTheme, ...colours(dark)]) };

// Design v1 tokens exist in the light theme only.
const V1_PAIRS: [fg: string, bg: string, min: number][] = [
  ...["surface-canvas", "surface-sidebar", "surface-sunken"].flatMap((bg): [string, string, number][] => [
    ["text-primary", bg, TEXT],
    ["text-secondary", bg, TEXT],
    ["text-muted", bg, TEXT],
  ]),
  ["audio-me", "surface-canvas", NON_TEXT],
  ["audio-system", "surface-canvas", NON_TEXT],
  ["text-inverse", "danger", TEXT],
  ["text-inverse", "danger-hover", TEXT],
];

describe("design v1 light contrast", () => {
  it.each(V1_PAIRS)("%s on %s reaches %s:1", (fg, bg, min) => {
    const [a, b] = [lightTheme.get(fg), lightTheme.get(bg)];
    expect(a, `--color-${fg}`).toBeDefined();
    expect(b, `--color-${bg}`).toBeDefined();
    expect(ratio(a!, b!)).toBeGreaterThanOrEqual(min);
  });
});

describe.each(Object.entries(themes))("%s theme contrast", (_, theme) => {
  it.each(PAIRS)("%s on %s reaches %s:1", (fg, bg, min) => {
    const [a, b] = [theme.get(fg), theme.get(bg)];
    expect(a, `--color-${fg}`).toBeDefined();
    expect(b, `--color-${bg}`).toBeDefined();
    expect(ratio(a!, b!)).toBeGreaterThanOrEqual(min);
  });
});
