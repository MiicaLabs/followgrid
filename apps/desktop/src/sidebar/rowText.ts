import type { MeetingDto } from "@followgrid/protocol-ts";
import { t } from "../i18n";
import { dayLabel, durationLabel, meetingLength, preparationLabel, recordingLabel, startOfDay } from "../rules/format";
import type { Digest, RowNote } from "./digest";

/** The sidebar heading of a day: today, yesterday, "this week" for the other days since Monday, else the date. */
export function groupLabel(ms: number, now = Date.now()): string {
  const today = new Date(startOfDay(now));
  const yesterday = new Date(today).setDate(today.getDate() - 1);
  const monday = new Date(today).setDate(today.getDate() - ((today.getDay() + 6) % 7));
  const day = startOfDay(ms);
  return day < yesterday && day >= monday ? t().format.thisWeek : dayLabel(ms, now);
}

/** The part of a finished meeting that is missing because something went wrong. */
function failureLabel(meeting: MeetingDto): string | null {
  if (meeting.status === "failed") return t().format.interrupted;
  if (meeting.transcript_state === "failed") return t().format.transcriptFailed;
  return meeting.summary_state === "failed" ? t().format.summaryFailed : null;
}

/** A sidebar row's second line: "12 min · 3 decisions · 2 actions", or what the meeting is doing now. */
export function meetingSubtitle(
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
    if (digest.decisions > 0) parts.push(t().format.decisions(digest.decisions));
    if (digest.actions > 0) parts.push(t().format.actions(digest.actions));
  }
  return parts.join(" · ");
}
