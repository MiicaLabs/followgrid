import type { ActionCardDto, MeetingSummaryDto } from "@followgrid/protocol-ts";

/** What the sidebar row and the home page say about a finished meeting. */
export interface Digest {
  summary: MeetingSummaryDto | null;
  decisions: number;
  actions: number;
  /** Action cards waiting for the user's decision. */
  waiting: number;
}

export type RowNote = "waiting" | "review" | "counts" | "none";

export function digestOf(summary: MeetingSummaryDto | null, cards: ActionCardDto[]): Digest {
  return {
    summary,
    decisions: summary?.decisions.length ?? 0,
    actions: summary?.action_items.length ?? 0,
    waiting: cards.filter((card) => card.state === "pending_review").length,
  };
}

/** Waiting cards come first, then a summary to review, then the counts; nothing when there is nothing to say. */
export function rowNote(digest: Digest | undefined, toReview: boolean): RowNote {
  if (digest && digest.waiting > 0) return "waiting";
  if (toReview) return "review";
  if (digest && (digest.decisions > 0 || digest.actions > 0)) return "counts";
  return "none";
}

export const totalWaiting = (digests: Map<string, Digest>): number =>
  [...digests.values()].reduce((sum, digest) => sum + digest.waiting, 0);
