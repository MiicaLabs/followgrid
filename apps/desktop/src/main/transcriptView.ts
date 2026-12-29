import type { AudioSourceDto, NoteDto, SegmentDto } from "@followgrid/protocol-ts";

export type VoiceFilter = "all" | AudioSourceDto;

const spoken = (segments: SegmentDto[], source: AudioSourceDto) =>
  segments.filter((s) => s.source === source).reduce((sum, s) => sum + Math.max(0, s.end_ms - s.start_ms), 0);

/** Whole-percent talk share of each voice; the two sum to 100, or both 0 when nobody spoke. */
export function talkShare(segments: SegmentDto[]): { mic: number; system: number } {
  const mic = spoken(segments, "mic");
  const total = mic + spoken(segments, "system");
  if (total === 0) return { mic: 0, system: 0 };
  const share = Math.round((mic / total) * 100);
  return { mic: share, system: 100 - share };
}

/** One voice's segments as fractions of the meeting length (0 to 1), for the strip. */
export function laneBars(segments: SegmentDto[], source: AudioSourceDto, totalMs: number) {
  if (totalMs <= 0) return [];
  return segments
    .filter((s) => s.source === source)
    .map((s) => {
      const left = Math.min(1, Math.max(0, s.start_ms / totalMs));
      return { left, width: Math.min(1 - left, Math.max(0, (s.end_ms - s.start_ms) / totalMs)) };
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
