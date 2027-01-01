import type { MeetingDto } from "@followgrid/protocol-ts";
import type { Digest } from "../sidebar/digest";

/** A decision or a next step of a recent meeting. */
export interface Takeaway {
  meeting: MeetingDto;
  kind: "decision" | "action";
  text: string;
  /** Where it was said; null when the summary does not know. */
  atMs: number | null;
}

const MOST = 5;

/** The first decision, then the first next step, of each recent meeting. */
export function takeaways(meetings: MeetingDto[], digests: Map<string, Digest>): Takeaway[] {
  return meetings
    .flatMap((meeting) => {
      const summary = digests.get(meeting.id)?.summary;
      return [
        { kind: "decision" as const, item: summary?.decisions[0] },
        { kind: "action" as const, item: summary?.action_items[0] },
      ].flatMap(({ kind, item }) =>
        item ? [{ meeting, kind, text: item.text, atMs: item.citations[0]?.at_ms ?? null }] : [],
      );
    })
    .slice(0, MOST);
}
