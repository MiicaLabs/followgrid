import { createSignal } from "solid-js";
import type { MeetingDto } from "@followgrid/protocol-ts";
import { getMeetingSummary, listActionCards } from "../ipc";
import { digestOf, type Digest } from "./digest";

/** The summary and the counts per recent meeting, loaded from the stored summary and action cards. A failed load leaves the row without counts. */
export function createDigests() {
  const [digests, setDigests] = createSignal(new Map<string, Digest>());
  const seen = new Map<string, string>();

  const load = async (id: string) => {
    try {
      const [summary, cards] = await Promise.all([getMeetingSummary(id), listActionCards(id)]);
      setDigests((current) => new Map(current).set(id, digestOf(summary, cards)));
    } catch {
      seen.delete(id);
    }
  };

  /** Loads the meetings that are new or whose post-call state moved since the last call; `force` reloads these ids too. */
  const sync = (meetings: MeetingDto[], force: string[] = []) => {
    for (const meeting of meetings) {
      if (meeting.status !== "ready") continue;
      const fingerprint = `${meeting.summary_state}/${meeting.transcript_state}`;
      if (seen.get(meeting.id) === fingerprint && !force.includes(meeting.id)) continue;
      seen.set(meeting.id, fingerprint);
      void load(meeting.id);
    }
  };

  return { digests, sync };
}
