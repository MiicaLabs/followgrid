import type { MeetingDto } from "@followgrid/protocol-ts";
import { describe, expect, it } from "vitest";
import type { Digest } from "../sidebar/digest";
import { takeaways } from "./takeaways";

const meeting = (id: string) => ({ id }) as MeetingDto;
const item = (text: string, at_ms?: number) => ({ text, citations: at_ms === undefined ? [] : [{ at_ms }] });
const digest = (decisions: object[], action_items: object[]) => ({ summary: { decisions, action_items } }) as unknown as Digest;

describe("takeaways", () => {
  it("takes the first decision and the first next step of each meeting, in order", () => {
    const digests = new Map([
      ["a", digest([item("Ship", 4000), item("Later")], [item("Write")])],
      ["b", digest([], [item("Call", 9000)])],
    ]);
    const found = takeaways([meeting("a"), meeting("b"), meeting("unread")], digests);
    expect(found.map(({ meeting, kind, text, atMs }) => [meeting.id, kind, text, atMs])).toEqual([
      ["a", "decision", "Ship", 4000],
      ["a", "action", "Write", null],
      ["b", "action", "Call", 9000],
    ]);
  });

  it("stops at five", () => {
    const ids = ["a", "b", "c", "d"];
    const digests = new Map(ids.map((id) => [id, digest([item("Ship")], [item("Write")])]));
    expect(takeaways(ids.map(meeting), digests)).toHaveLength(5);
  });
});
