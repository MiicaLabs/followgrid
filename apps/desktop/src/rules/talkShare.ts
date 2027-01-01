import type { AudioSourceDto, SegmentDto } from "@followgrid/protocol-ts";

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
