import { describe, expect, it } from "vitest";
import type { MeetingSummaryDto } from "@followgrid/protocol-ts";
import { canSummarize, summaryText } from "./summaryText";

const labels = { decisions: "Decisions", actionItems: "Actions", openQuestions: "Questions", nothing: "Nothing noted." };
const item = (text: string) => ({ text, noted: false, citations: [] });
const summary = (overview: string, decisions = [item("Ship Friday")]): MeetingSummaryDto =>
  ({ overview, decisions, action_items: [], open_questions: [] }) as unknown as MeetingSummaryDto;

describe("summaryText", () => {
  it("writes the overview and each section, an empty one as its empty line", () => {
    expect(summaryText(summary("Sync on the release."), labels)).toBe(
      "Sync on the release.\n\nDecisions\n- Ship Friday\n\nActions\nNothing noted.\n\nQuestions\nNothing noted.",
    );
  });

  it("leaves out an empty overview", () => {
    expect(summaryText(summary(""), labels).startsWith("Decisions\n- Ship Friday")).toBe(true);
  });
});

describe("canSummarize", () => {
  it("needs a transcript or a written note", () => {
    expect(canSummarize([], [])).toBe(false);
    expect(canSummarize([], [{ content_md: " \n" }])).toBe(false);
    expect(canSummarize([], [{ content_md: "Call back Friday" }])).toBe(true);
    expect(canSummarize([{}], [])).toBe(true);
  });
});
