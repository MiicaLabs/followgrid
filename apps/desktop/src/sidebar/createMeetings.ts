import { createSignal } from "solid-js";
import type { MeetingDto } from "@followgrid/protocol-ts";
import { listMeetings } from "../ipc";
import { preparationSteps } from "../rules/preparation";
import { rowNote, totalWaiting } from "./digest";
import { createDigests } from "./digests";
import type { MeetingRow } from "./meetingGroups";
import { appStore, markReviewed, needsReview } from "./reviewed";
import { rowText } from "./rowText";
import { createTalkShares } from "./talkShares";

const MEETINGS_LIMIT = 100;

/** The recent meetings, what each row says about them, and the actions waiting in them. */
export function createMeetings() {
  const [recent, setRecent] = createSignal<MeetingDto[]>([]);
  // An empty list only means no meetings once it has been read.
  const [loaded, setLoaded] = createSignal(false);
  const [failed, setFailed] = createSignal(false);
  // The reviewed ids live in local storage, which is not reactive: this tells the rows to read it again.
  const [reviewedTick, setReviewedTick] = createSignal(0);
  const { digests, sync } = createDigests();
  const { shares, read: readShare } = createTalkShares();

  /** Reads the list again; null when it could not be read, which the list says while it keeps what it shows. */
  const read = async (): Promise<MeetingDto[] | null> => {
    let list: MeetingDto[];
    try {
      list = await listMeetings(MEETINGS_LIMIT);
    } catch {
      setFailed(true);
      return null;
    }
    setRecent(list);
    setLoaded(true);
    setFailed(false);
    sync(list);
    return list;
  };

  /** The meetings with actions waiting for a decision. */
  const waiting = () => recent().filter((meeting) => (digests().get(meeting.id)?.waiting ?? 0) > 0);

  const row = (meeting: MeetingDto, paused: boolean): MeetingRow => {
    reviewedTick();
    const digest = digests().get(meeting.id);
    const note = rowNote(digest, meeting.summary_state === "done" && needsReview(appStore, meeting));
    return {
      id: meeting.id,
      ...rowText(meeting, note, digest, paused),
      share: shares().get(meeting.id),
      orb: meeting.status === "recording" && !paused ? "recording" : meeting.status === "failed" ? "interrupted" : undefined,
      transcribed: meeting.transcript_state === "done",
      preparing: meeting.preparation ? preparationSteps(meeting.preparation) : undefined,
    };
  };

  return {
    recent,
    loaded,
    failed,
    digests,
    read,
    row,
    readShare: (id: string) => void readShare(id),
    waiting,
    waitingCount: () => totalWaiting(digests()),
    /** Counts the actions again. An event names the card, not the meeting: the open one and those waiting are read. */
    recount: (open: string | null) => {
      const ids = waiting().map((meeting) => meeting.id);
      sync(recent(), open === null ? ids : [open, ...ids]);
    },
    review: (id: string) => {
      markReviewed(appStore, id);
      setReviewedTick((n) => n + 1);
    },
  };
}
