import type { MeetingDto, PreparationDto } from "@followgrid/protocol-ts";
import { type Digest, type RowNote } from "./main/digest";
import { language, t } from "./i18n";
import { transcribedPercent } from "./main/preparationView";
import { fullDate, sentenceCase } from "./main/time";

const startOfDay = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);

/** Title given to a meeting started from the app, shared by the popover and the main window. */
export const defaultMeetingTitle = () => t().format.meetingTitle(new Date().toLocaleString(language()));

// The whole of what `defaultMeetingTitle` writes, in either language, with or without the "à" of older ICU.
const DEFAULT_TITLE =
  /^(?:Réunion du \d\d\/\d\d\/\d{4}(?: à)? \d\d:\d\d:\d\d|Meeting \d{1,2}\/\d{1,2}\/\d{4}, \d{1,2}:\d\d:\d\d\s[AP]M)$/;

/**
 * A title as shown: a default one reads "Meeting", any other as stored. Pass the start time where no date
 * stands next to it.
 */
export function displayTitle(title: string, startedAtMs?: number): string {
  if (!DEFAULT_TITLE.test(title)) return title;
  const name = t().format.defaultTitle;
  if (startedAtMs === undefined) return name;
  return `${name} · ${dayLabel(startedAtMs)} ${startTime({ started_at_ms: startedAtMs })}`;
}

/** "Today", "Yesterday", else a short local date (with the year when it is not this one). */
export function dayLabel(ms: number, now = Date.now()): string {
  const day = startOfDay(ms);
  const today = startOfDay(now);
  if (day === today) return t().format.today;
  const yesterday = new Date(today);
  yesterday.setDate(yesterday.getDate() - 1);
  if (day === yesterday.getTime()) return t().format.yesterday;
  const sameYear = new Date(ms).getFullYear() === new Date(now).getFullYear();
  return sentenceCase(
    new Date(ms).toLocaleDateString(language(), {
      weekday: "short",
      day: "numeric",
      month: "short",
      year: sameYear ? undefined : "numeric",
    }),
  );
}

/** The sidebar heading of a day: today, yesterday, "this week" for the other days since Monday, else the date. */
export function groupLabel(ms: number, now = Date.now()): string {
  const today = new Date(startOfDay(now));
  const yesterday = new Date(today).setDate(today.getDate() - 1);
  const monday = new Date(today).setDate(today.getDate() - ((today.getDay() + 6) % 7));
  const day = startOfDay(ms);
  return day < yesterday && day >= monday ? t().format.thisWeek : dayLabel(ms, now);
}

/** "12 min", "1 h 05", or "under a minute". */
export function durationLabel(ms: number): string {
  const minutes = Math.floor(ms / 60_000);
  if (minutes < 1) return t().format.underAMinute;
  if (minutes < 60) return t().format.minutes(minutes);
  return `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, "0")}`;
}

/** The step under way, short enough for a sidebar row: "Transcribing · 42 %". The time left is on the card. */
export function preparationLabel(preparation: PreparationDto): string {
  if (preparation.stage === "summarizing") return t().format.summarizing;
  if (preparation.stage === "indexing") return t().format.indexing;
  return t().format.preparing(transcribedPercent(preparation));
}

const recordingLabel = (paused: boolean) => (paused ? t().format.paused : t().format.inProgress);

/** The part of a finished meeting that is missing because something went wrong. */
function failureLabel(meeting: MeetingDto): string | null {
  if (meeting.status === "failed") return t().format.interrupted;
  if (meeting.transcript_state === "failed") return t().format.transcriptFailed;
  return meeting.summary_state === "failed" ? t().format.summaryFailed : null;
}

/** "Saturday 5 December · 08:02 · 12 min · Zoom": the line above a meeting's title; no app for a whole-system capture. */
export function meetingMeta(meeting: MeetingDto, paused = false, now = Date.now()): string {
  const { started_at_ms: start, ended_at_ms: end } = meeting;
  const duration =
    meeting.status === "recording"
      ? recordingLabel(paused)
      : end !== null && end >= start
        ? durationLabel(end - start)
        : null;
  return [fullDate(start, now, language()), startTime(meeting), duration, meeting.capture_app]
    .filter(Boolean)
    .join(" · ");
}

/** "08:02", the start time in the user's locale. */
export const startTime = (meeting: Pick<MeetingDto, "started_at_ms">) =>
  new Date(meeting.started_at_ms).toLocaleTimeString(language(), { hour: "2-digit", minute: "2-digit" });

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
  if (meeting.ended_at_ms !== null && meeting.ended_at_ms >= meeting.started_at_ms) {
    parts.push(durationLabel(meeting.ended_at_ms - meeting.started_at_ms));
  }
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
