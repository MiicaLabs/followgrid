import { describe, expect, it } from "vitest";
import type { NoteDto, SegmentDto } from "@followgrid/protocol-ts";
import { activeLine, laneBars, lineAt, matchPieces, moments, parseEngine, stripLength, turns, visibleLines } from "./transcriptView";

const seg = (source: "mic" | "system", start_ms: number, end_ms: number, text = "x"): SegmentDto => ({
  source,
  start_ms,
  end_ms,
  text,
});
const note = (timestamp_ms: number, tag: string | null): NoteDto => ({ timestamp_ms, tag, doc_json: "{}", content_md: "" });

describe("laneBars and stripLength", () => {
  it("places a voice's segments as fractions of the length and keeps them inside it", () => {
    const segments = [seg("mic", 0, 25_000), seg("system", 25_000, 50_000), seg("mic", 90_000, 120_000)];
    expect(laneBars(segments, "mic", 100_000)).toEqual([
      { left: 0, width: 0.25 },
      { left: 0.9, width: expect.closeTo(0.1) },
    ]);
    expect(laneBars(segments, "mic", 0)).toEqual([]);
  });

  it("draws one bar for passages less than a second apart", () => {
    const segments = [seg("mic", 0, 2000), seg("system", 1000, 1500), seg("mic", 2999, 4000), seg("mic", 5000, 6000)];
    expect(laneBars(segments, "mic", 10_000)).toEqual([
      { left: 0, width: 0.4 },
      { left: 0.5, width: expect.closeTo(0.1) },
    ]);
  });

  it("takes the audio's length once known, else the end of the last line", () => {
    const segments = [seg("mic", 0, 800), seg("system", 800, 1500)];
    expect(stripLength(segments, 2000)).toBe(2000);
    expect(stripLength(segments, 0)).toBe(1500);
  });
});

describe("visibleLines", () => {
  const segments = [seg("mic", 0, 1, "Le périmètre est figé"), seg("system", 1, 2, "D'accord"), seg("mic", 2, 3, "Ça marche")];

  it("matches ignoring case and accents, and keeps original indexes", () => {
    expect(visibleLines(segments, "PERIMETRE", "all")).toEqual([0]);
    expect(visibleLines(segments, "ca marche", "all")).toEqual([2]);
    expect(visibleLines(segments, "zzz", "all")).toEqual([]);
  });

  it("filters by voice together with the search, and shows everything for an empty query", () => {
    expect(visibleLines(segments, "", "all")).toEqual([0, 1, 2]);
    expect(visibleLines(segments, "", "mic")).toEqual([0, 2]);
    expect(visibleLines(segments, "d'acc", "mic")).toEqual([]);
  });
});

describe("lineAt and moments", () => {
  const segments = [seg("mic", 1000, 2000), seg("system", 2000, 3000), seg("mic", 5000, 6000)];

  it("finds the last line starting at or before the time, the first when earlier", () => {
    expect(lineAt(segments, 500)).toBe(0);
    expect(lineAt(segments, 2500)).toBe(1);
    expect(lineAt(segments, 5000)).toBe(2);
    expect(lineAt(segments, 99_000)).toBe(2);
    expect(lineAt([], 10)).toBe(-1);
  });

  it("keeps tagged notes and notes with a time, in time order, and drops the meeting note", () => {
    expect(moments([note(9000, "action"), note(0, null), note(3000, null), note(0, "marker")]).map((n) => n.timestamp_ms)).toEqual([
      0, 3000, 9000,
    ]);
  });
});

describe("parseEngine", () => {
  it("reads local, a cloud host, and treats anything else as unknown", () => {
    expect(parseEngine("local")).toEqual({ kind: "local" });
    expect(parseEngine("cloud:api.mistral.ai")).toEqual({ kind: "cloud", host: "api.mistral.ai" });
    expect(parseEngine("cloud:")).toBeNull();
    expect(parseEngine(null)).toBeNull();
    expect(parseEngine("other")).toBeNull();
  });
});

describe("activeLine", () => {
  // A 40 s passage of one voice with a short answer of the other inside it, then silence.
  const spoken = [{ start_ms: 0, end_ms: 40_000 }, { start_ms: 10_000, end_ms: 12_000 }, { start_ms: 50_000, end_ms: 60_000 }] as SegmentDto[];

  it("goes back to the long passage once the answer inside it has ended", () => {
    expect([0, 11_000, 20_000, 55_000].map((ms) => activeLine(spoken, ms))).toEqual([0, 1, 0, 2]);
  });

  it("is -1 in a silence or without lines", () => {
    expect(activeLine(spoken, 45_000)).toBe(-1);
    expect(activeLine([], 0)).toBe(-1);
  });
});

describe("turns", () => {
  const segments = [seg("mic", 0, 1), seg("mic", 1, 2), seg("system", 2, 3), seg("system", 3, 4), seg("system", 4, 5)];
  const shape = (shown: number[], mixed = false) => turns(segments, shown, mixed).map((turn) => turn.map((line) => line.index));

  it("groups the lines in a row by the same voice", () => {
    expect(shape([0, 1, 2, 3, 4])).toEqual([[0, 1], [2, 3, 4]]);
  });

  it("keeps lines apart when the search hid one between them, or when the voices are mixed", () => {
    expect(shape([0, 2, 4])).toEqual([[0], [2], [4]]);
    expect(shape([0, 1], true)).toEqual([[0], [1]]);
  });
});

describe("matchPieces", () => {
  const marked = (text: string, query: string) =>
    matchPieces(text, query)
      .map((piece) => (piece.match ? `[${piece.text}]` : piece.text))
      .join("");

  it("finds every match whatever the case and the accents, composed or not", () => {
    expect(marked("Décembre, puis décembre.", "DECEMBRE")).toBe("[Décembre], puis [décembre].");
    expect(marked("Un e\u0301te\u0301 calme", "été")).toBe("Un [e\u0301te\u0301] calme");
  });

  it("leaves the text whole without a query or a match", () => {
    expect(matchPieces("Bonjour", " ")).toEqual([{ text: "Bonjour", match: false }]);
    expect(matchPieces("Bonjour", "budget")).toEqual([{ text: "Bonjour", match: false }]);
  });
});
