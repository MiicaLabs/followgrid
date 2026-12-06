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
