import { describe, expect, it } from "vitest";
import type { ActionCardDto, MeetingDto, MeetingSummaryDto } from "@followgrid/protocol-ts";
import { digestOf, firstWaiting, rowNote, totalWaiting, type Digest } from "./digest";

const summary = (decisions: number, actions: number) =>
  ({ decisions: Array(decisions).fill({}), action_items: Array(actions).fill({}) }) as unknown as MeetingSummaryDto;
const card = (state: string) => ({ state }) as unknown as ActionCardDto;
const meeting = (id: string) => ({ id }) as MeetingDto;

describe("digestOf", () => {
  it("counts the summary items and the cards waiting for a decision", () => {
    expect(digestOf(summary(2, 3), [card("pending_review"), card("executed"), card("pending_review")])).toEqual({
      decisions: 2,
      actions: 3,
      waiting: 2,
    });
  });

  it("is empty without a summary or cards", () => {
    expect(digestOf(null, [])).toEqual({ decisions: 0, actions: 0, waiting: 0 });
  });
});

describe("rowNote", () => {
  const counts: Digest = { decisions: 1, actions: 0, waiting: 0 };
  it("puts waiting cards before a review, and a review before the counts", () => {
    expect(rowNote({ ...counts, waiting: 3 }, true)).toBe("waiting");
    expect(rowNote(counts, true)).toBe("review");
    expect(rowNote(counts, false)).toBe("counts");
  });

  it("says nothing when there is nothing to say", () => {
    expect(rowNote(undefined, false)).toBe("none");
    expect(rowNote({ decisions: 0, actions: 0, waiting: 0 }, false)).toBe("none");
  });
});

describe("waiting cards across meetings", () => {
  const digests = new Map<string, Digest>([
    ["a", { decisions: 0, actions: 0, waiting: 0 }],
    ["b", { decisions: 0, actions: 0, waiting: 2 }],
    ["c", { decisions: 0, actions: 0, waiting: 1 }],
  ]);

  it("totals them and opens the newest meeting that has some", () => {
    expect(totalWaiting(digests)).toBe(3);
    expect(firstWaiting([meeting("a"), meeting("b"), meeting("c")], digests)).toBe("b");
  });

  it("opens nothing when none waits", () => {
    expect(firstWaiting([meeting("a")], digests)).toBeNull();
  });
});
