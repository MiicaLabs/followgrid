import { describe, expect, it } from "vitest";

const app = import.meta.glob(
  ["../../../apps/desktop/src/**/*.{css,ts,tsx}", "!**/*.test.ts"],
  { query: "?raw", import: "default", eager: true },
);
const tokens = import.meta.glob("../src/*.css", { query: "?raw", import: "default", eager: true });
const uiSdk = import.meta.glob("../../../apps/desktop/node_modules/@ui-sdk/{core,solid}/dist/**/*.{js,css}", {
  query: "?raw",
  import: "default",
  eager: true,
});

const NAMED =
  "white|black|red|green|blue|yellow|orange|purple|pink|gr[ae]y|silver|maroon|olive|lime|aqua|teal|navy|fuchsia|cyan|magenta|brown|gold|indigo|violet|coral|salmon|crimson|tomato|orchid|plum|khaki|ivory|beige";
const RAW_COLOUR = [
  /#(?:[\da-f]{8}|[\da-f]{6}|[\da-f]{3,4})(?![\w-])|(?<![\w-])(?:rgba?|hsla?|hwb|lab|lch|oklab|oklch)\(/gi,
  // A colour name is only a colour in the value of a property or attribute that takes one.
  new RegExp(
    `(?:color|background|border|outline|fill|stroke|shadow|caret|accent)[\\w-]*["']?\\s*[:=]\\s*["'\`]?[^;{}"'\`]*?(?<![\\w-])(?:${NAMED})(?![\\w-])`,
    "gi",
  ),
];
const SIZE = /(?<![\w-])(font-size|fontSize|border(?:-[a-z]+){0,2}-radius|border(?:[A-Z][a-z]+){0,2}Radius)["']?\s*:\s*["'`]?([^;{}"'`\n,]*)/g;
/** `text-[13px]`, `rounded-t-[6px]`: a size written in a class instead of a name of the theme. */
const CLASS_SIZE = /(?<![\w-])(?:text|rounded(?:-[a-z]{1,2})?)-\[([^\]]*)\]/g;
// `bg-(--name)` is the class form of var().
const READ = /(?:var\(\s*|-\(|getPropertyValue\(\s*["'`])(--[\w-]+)(?![\w$-])/g;
const DEFINITION = /(?:(?<![\w-])(?=--[\w-]+["']?\s*:)|setProperty\(\s*["'`])(--[\w-]+)/g;

const names = (sources: string[], pattern: RegExp) =>
  new Set(sources.flatMap((source) => [...source.matchAll(pattern)].map((match) => match[1]!)));

/** Comments become spaces, so line numbers stay true. Strings are matched first to keep their `//`. */
const uncommented = (path: string, source: string) =>
  source.replace(
    path.endsWith(".css") ? /\/\*[\s\S]*?\*\//g : /("(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|`(?:\\.|[^`\\])*`)|\/\*[\s\S]*?\*\/|\/\/.*/g,
    (match, string) => (typeof string === "string" ? match : match.replace(/[^\n]/g, " ")),
  );

/** A mask only reads alpha, so `#000` is allowed in a mask and in a variable the same file masks with. */
const unmasked = (source: string) => {
  const masks = names([source], /mask(?:-image)?\s*:\s*var\((--[\w-]+)/g);
  return source.replace(/(?<![\w-])(mask(?:-image)?|--[\w-]+)\s*:[^;{}]*/g, (declaration, property: string) =>
    property.startsWith("mask") || masks.has(property) ? declaration.replace(/#000(?![\w-])/g, "    ") : declaration,
  );
};

/** The theme file is where the colours are written, and only as the value of a variable. */
const withoutTokenColours = (source: string) =>
  source.replace(/(?<![\w-])--[\w-]+\s*:[^;{}]*;/g, (declaration) => declaration.replace(/#[\da-f]{6}\b|\brgb\(/gi, " "));

function scan(path: string, source: string, website: Set<string>, defined: (name: string) => boolean): string[] {
  const code = uncommented(path, source);
  const found: string[] = [];
  const report = (index: number, rule: string, text: string) =>
    found.push(`${path}:${code.slice(0, index).split("\n").length} ${rule}: ${text.replace(/\s+/g, " ").trim()}`);

  for (const pattern of RAW_COLOUR) {
    for (const match of unmasked(code).matchAll(pattern)) report(match.index, "raw colour", match[0]);
  }
  for (const match of code.matchAll(SIZE)) {
    let value = match[2]!.replace(/--[\w-]+/g, "");
    if (match[1] !== "font-size" && match[1] !== "fontSize") value = value.replace(/(?<![\d.])50%/g, "");
    if (/[1-9]/.test(value)) report(match.index, "raw size", match[0]);
  }
  for (const match of code.matchAll(CLASS_SIZE)) {
    if (/[1-9]/.test(match[1]!.replace(/--[\w-]+/g, ""))) report(match.index, "raw size", match[0]);
  }
  for (const match of code.matchAll(READ)) {
    const name = match[1]!;
    if (website.has(name)) report(match.index, "website token", name);
    else if (!defined(name)) report(match.index, "undefined variable", name);
  }
  return found;
}

const runtime = Object.values(uiSdk);
const runtimeNames = names(runtime, /(--[a-z][\w-]*)/g);
const runtimePrefixes = [...names(runtime, /(--[a-z][\w-]*-)\$\{/g)];
const own = names(Object.entries(app).map(([path, source]) => uncommented(path, source)), DEFINITION);
// The app does not load the website's tokens: a name it does not define itself is empty there.
const website = new Set([...names(Object.values(tokens), DEFINITION)].filter((name) => !own.has(name)));
const defined = (name: string) =>
  own.has(name) || runtimeNames.has(name) || runtimePrefixes.some((prefix) => name.startsWith(prefix));

describe("desktop app styles", () => {
  it("read only the app's tokens and write no raw colour or size", () => {
    // Empty inputs would pass silently.
    expect(Object.keys(app).length).toBeGreaterThan(20);
    expect(runtime.length).toBeGreaterThan(0);
    expect(website.size).toBeGreaterThan(0);
    const found = Object.entries(app).flatMap(([path, source]) =>
      scan(path.replace(/^(\.\.\/)+/, ""), path.endsWith("/src/styles.css") ? withoutTokenColours(source) : source, website, defined),
    );
    expect(found).toEqual([]);
  });

  it("set text through the role tokens", () => {
    const found = Object.entries(app)
      .filter(([path]) => path.endsWith(".css") && !path.includes("/gallery/"))
      .flatMap(([path, source]) =>
        [...uncommented(path, source).matchAll(/(?<![\w-])(?:font-size|font-weight|line-height)\s*:[^;}]*/g)].map(
          (match) => `${path} ${match[0]}`,
        ),
      );
    expect(found).toEqual([]);
  });

  it("set text through the role classes", () => {
    const found = Object.entries(app)
      .filter(([path]) => path.endsWith(".tsx") || path.includes("/components/"))
      .flatMap(([path, source]) =>
        [...uncommented(path, source).matchAll(/(?<![\w-])(?:leading-[\w[]+|font-(?:light|regular|medium|semibold|\[)[\w-]*)/g)].map(
          (match) => `${path} ${match[0]}`,
        ),
      );
    expect(found).toEqual([]);
  });

  const check = (source: string, path = "a.css") => scan(path, source, new Set(["--web"]), (name) => name === "--ok");

  it.each([
    ["raw colour", ".a { color: #fff; }", "/* #fff */ .a { white-space: nowrap; color: var(--ok); }"],
    ["raw colour", ".a { background: color-mix(in srgb, var(--ok), white); }", ".red-dot { color: currentColor; }"],
    ["raw colour", ".a { --s: linear-gradient(#000, transparent); }", ".a { --ok: linear-gradient(#000, transparent); mask: var(--ok); }"],
    ["raw size", ".a { font-size: 13px; }", ".a { font-size: var(--ok); }"],
    ["raw size", ".a { border-radius: calc(var(--ok) - 2px); }", ".a { border-radius: 50%; border-top-left-radius: 0; }"],
    ["raw size", '<i class="rounded-t-[6px]" />', '<i class="rounded-[inherit] text-label w-[6px]" />'],
    ["undefined variable", '<i class="bg-(--nope)" />', '<i class="bg-(--ok)" />'],
    ["website token", ".a { gap: var(--web); }", ".a { gap: var(--ok); }"],
    ["undefined variable", ".a { gap: var(--nope, 4px); }", ".a { gap: var(--ok, 4px); }"],
  ])("refuses a %s", (rule, bad, good) => {
    expect(check(bad)).toEqual([expect.stringContaining(rule)]);
    expect(check(good)).toEqual([]);
  });

  it("reads TSX inline styles and skips comments and built names", () => {
    expect(check('// #fff\n<i style={{ "border-radius": 6 }} />', "a.tsx")).toEqual(["a.tsx:2 raw size: border-radius\": 6"]);
    expect(check('<i style={{ color: `var(--color-${name})` }} href="https://x.test/#cartes" />', "a.tsx")).toEqual([]);
  });
});
