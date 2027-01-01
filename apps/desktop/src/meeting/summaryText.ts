import type { MeetingSummaryDto, SummaryItemDto } from "@followgrid/protocol-ts";

export interface SummaryLabels {
  decisions: string;
  actionItems: string;
  openQuestions: string;
  nothing: string;
}

/** The summary as plain text: the overview, then each section as its label and `- item` lines. */
export function summaryText(summary: MeetingSummaryDto, labels: SummaryLabels): string {
  const section = (title: string, items: SummaryItemDto[]) =>
    [title, ...(items.length > 0 ? items.map((item) => `- ${item.text}`) : [labels.nothing])].join("\n");
  return [
    summary.overview,
    section(labels.decisions, summary.decisions),
    section(labels.actionItems, summary.action_items),
    section(labels.openQuestions, summary.open_questions),
  ]
    .filter((part) => part !== "")
    .join("\n\n");
}

/** A summary has something to be written from: a transcript or a note, the daemon's own rule. */
export const canSummarize = (segments: readonly unknown[], notes: readonly { content_md: string }[]): boolean =>
  segments.length > 0 || notes.some((note) => note.content_md.trim() !== "");

/** The moments shown beside an item: two less than five seconds apart lead to the same place. */
export const distinctMoments = <T extends { at_ms: number }>(moments: readonly T[]): T[] =>
  moments.reduce<T[]>(
    (kept, moment) => (kept.some((other) => Math.abs(other.at_ms - moment.at_ms) < 5000) ? kept : [...kept, moment]),
    [],
  );
