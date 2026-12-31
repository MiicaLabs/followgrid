import type { AudioSourceDto, NoteDto, SegmentDto } from "@followgrid/protocol-ts";
import type { Piece } from "../search/snippet";

export type VoiceFilter = "all" | AudioSourceDto;

/** One voice's turns as fractions of the meeting length (0 to 1), for the strip. Passages less than a second
 * apart make one turn. */
export function laneBars(segments: SegmentDto[], source: AudioSourceDto, totalMs: number) {
  if (totalMs <= 0) return [];
  const turns: { start: number; end: number }[] = [];
  for (const s of segments) {
    if (s.source !== source) continue;
    const last = turns.at(-1);
    if (last && s.start_ms - last.end < 1000) last.end = Math.max(last.end, s.end_ms);
    else turns.push({ start: s.start_ms, end: s.end_ms });
  }
  return turns.map(({ start, end }) => {
    const left = Math.min(1, Math.max(0, start / totalMs));
    return { left, width: Math.min(1 - left, Math.max(0, (end - start) / totalMs)) };
  });
}

/** The meeting length for the strip: the audio's, once known, else the end of the last line. */
export const stripLength = (segments: SegmentDto[], audioMs: number) =>
  audioMs > 0 ? audioMs : segments.reduce((end, s) => Math.max(end, s.end_ms), 0);

const plain = (text: string) =>
  text
    .normalize("NFD")
    .replace(/\p{M}/gu, "")
    .toLowerCase();

/** Indexes of the lines to show: those of the chosen voice whose text holds the query, ignoring case and accents. */
export function visibleLines(segments: SegmentDto[], query: string, voice: VoiceFilter): number[] {
  const needle = plain(query.trim());
  const shown: number[] = [];
  segments.forEach((s, i) => {
    if (voice !== "all" && s.source !== voice) return;
    if (needle !== "" && !plain(s.text).includes(needle)) return;
    shown.push(i);
  });
  return shown;
}

/** Lines in a row by the same voice make one turn. With mixed voices nobody is told apart: each line stands alone. */
export function turns(segments: SegmentDto[], shown: number[], mixed: boolean) {
  const found: { index: number; segment: SegmentDto }[][] = [];
  for (const index of shown) {
    const line = { index, segment: segments[index]! };
    const turn = found.at(-1);
    const last = turn?.at(-1);
    if (!mixed && last?.index === index - 1 && last.segment.source === line.segment.source) turn!.push(line);
    else found.push([line]);
  }
  return found;
}

/** A line cut around the words of the query, ignoring case and accents as the search does. */
export function matchPieces(text: string, query: string): Piece[] {
  const needle = plain(query.trim());
  if (needle === "") return [{ text, match: false }];
  // Where each character of the plain text comes from: an accent on its own has none.
  const from: number[] = [];
  let folded = "";
  let at = 0;
  for (const char of text) {
    const bare = plain(char);
    folded += bare;
    for (let i = 0; i < bare.length; i++) from.push(at);
    at += char.length;
  }
  from.push(text.length);
  const pieces: Piece[] = [];
  let end = 0;
  for (let hit = folded.indexOf(needle); hit >= 0; hit = folded.indexOf(needle, hit + needle.length)) {
    pieces.push({ text: text.slice(end, from[hit]), match: false });
    end = from[hit + needle.length]!;
    pieces.push({ text: text.slice(from[hit], end), match: true });
  }
  pieces.push({ text: text.slice(end), match: false });
  return pieces.filter((piece) => piece.text !== "");
}

/** The line a note at `ms` belongs to: the last one starting at or before it, the first when it is earlier; -1 without lines. */
export function lineAt(segments: SegmentDto[], ms: number): number {
  if (segments.length === 0) return -1;
  let found = 0;
  for (let i = 0; i < segments.length; i++) {
    const segment = segments[i];
    if (segment && segment.start_ms <= ms) found = i;
    else break;
  }
  return found;
}

/**
 * The line being played: the latest one still being spoken at `ms`, or -1. The two voices overlap, so a
 * long passage stays the played one after a short answer inside it has ended.
 */
export function activeLine(segments: SegmentDto[], ms: number): number {
  for (let i = segments.length - 1; i >= 0; i--) {
    const segment = segments[i]!;
    if (segment.start_ms <= ms && ms <= segment.end_ms) return i;
  }
  return -1;
}

/** The notes taken at a moment (a tagged note or one with a time), in time order. */
export const moments = (notes: NoteDto[]) =>
  notes.filter((n) => n.timestamp_ms !== 0 || n.tag !== null).sort((a, b) => a.timestamp_ms - b.timestamp_ms);

/** What `meetings.transcript_engine` says: the local model, an endpoint's host, or nothing known. */
export function parseEngine(engine: string | null): { kind: "local" } | { kind: "cloud"; host: string } | null {
  if (engine === "local") return { kind: "local" };
  if (engine?.startsWith("cloud:") && engine.length > 6) return { kind: "cloud", host: engine.slice(6) };
  return null;
}
