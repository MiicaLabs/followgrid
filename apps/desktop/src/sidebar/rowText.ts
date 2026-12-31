import type { MeetingDto } from "@followgrid/protocol-ts";
import { language, t } from "../i18n";
import {
  durationLabel,
  meetingLength,
  nearDay,
  preparationLabel,
  recordingLabel,
  startTime,
  titleOnDay,
} from "../rules/format";
import { fullDate } from "../rules/time";
import type { Digest, RowNote } from "./digest";

/** The sidebar heading of a day: today, yesterday, else the full date. */
export const groupLabel = (ms: number, now = Date.now()): string => nearDay(ms, now) ?? fullDate(ms, now, language());

/** The part of a finished meeting that is missing because something went wrong. */
function failureLabel(meeting: MeetingDto): string | null {
  if (meeting.status === "failed") return t().format.interrupted;
  if (meeting.transcript_state === "failed") return t().format.transcriptFailed;
  return meeting.summary_state === "failed" ? t().format.summaryFailed : null;
}

/** How a meeting went, "12 min · 3 decisions", or what it is doing now. */
function meetingSubtitle(
  meeting: MeetingDto,
  note: RowNote,
  digest: Digest | undefined,
  paused = false,
): string {
  if (meeting.status === "recording") return recordingLabel(paused);
  if (meeting.preparation) return preparationLabel(meeting.preparation);
  const parts: string[] = [];
  const length = meetingLength(meeting);
  if (length !== null) parts.push(durationLabel(length));
  const failure = failureLabel(meeting);
  if (failure) parts.push(failure);
  else if (digest && note === "waiting") parts.push(t().format.waiting(digest.waiting));
  else if (note === "review") parts.push(t().format.toReview);
  else if (digest && note === "counts") {
    // The row holds one of them: a meeting is found again by what was decided.
    if (digest.decisions > 0) parts.push(t().format.decisions(digest.decisions));
    else parts.push(t().format.actions(digest.actions));
  }
  return parts.join(" · ");
}

/** The two lines of a sidebar row. The second starts with the time, unless the title has it. */
export function rowText(meeting: MeetingDto, note: RowNote, digest: Digest | undefined, paused = false) {
  const label = titleOnDay(meeting);
  const time = startTime(meeting);
  const subtitle = meetingSubtitle(meeting, note, digest, paused);
  return { label, detail: [label.includes(time) ? "" : time, subtitle].filter(Boolean).join(" · ") };
}
