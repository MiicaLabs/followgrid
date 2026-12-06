import type { MeetingDto, PreparationDto } from "@followgrid/protocol-ts";
import { type Digest, type RowNote } from "./main/digest";
import { language, t } from "./i18n";

const startOfDay = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);

/** Title given to a meeting started from the app, shared by the popover and the main window. */
export const defaultMeetingTitle = () => t().format.meetingTitle(new Date().toLocaleString(language()));

/** "Today", "Yesterday", else a short local date (with the year when it is not this one). */
export function dayLabel(ms: number, now = Date.now()): string {
  const day = startOfDay(ms);
  const today = startOfDay(now);
  if (day === today) return t().format.today;
  const yesterday = new Date(today);
  yesterday.setDate(yesterday.getDate() - 1);
  if (day === yesterday.getTime()) return t().format.yesterday;
  const sameYear = new Date(ms).getFullYear() === new Date(now).getFullYear();
  return new Date(ms).toLocaleDateString(language(), {
    weekday: "short",
    day: "numeric",
    month: "short",
    year: sameYear ? undefined : "numeric",
  });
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

/** "Transcribing (1/3) · 42 % · about 6 min left", the percent alone until a speed is known; then the later steps. */
export function preparationLabel(preparation: PreparationDto): string {
  if (preparation.stage === "summarizing") return t().format.summarizing;
  if (preparation.stage === "indexing") return t().format.indexing;
  const percent =
    preparation.total_ms > 0 ? Math.min(100, Math.floor((preparation.done_ms / preparation.total_ms) * 100)) : 0;
  if (preparation.eta_ms === null) return t().format.preparing(percent);
  if (preparation.eta_ms < 60_000) return t().format.preparingAlmost(percent);
  return t().format.preparingLeft(percent, durationLabel(preparation.eta_ms));
}

/** How far each of the three preparation steps (transcribe, summarize, index) has come, 0 to 1. */
export function preparationSteps(preparation: PreparationDto): [number, number, number] {
  if (preparation.stage === "summarizing") return [1, 0.5, 0];
  if (preparation.stage === "indexing") return [1, 1, 0.5];
  const done = preparation.total_ms > 0 ? Math.min(1, preparation.done_ms / preparation.total_ms) : 0;
  return [done, 0, 0];
}

/** "Today, 08:02 · 12 min": the day label ahead of {@link timeAndDuration}. */
export const meetingMeta = (meeting: MeetingDto) =>
  `${dayLabel(meeting.started_at_ms)}, ${timeAndDuration(meeting)}`;

/** "08:02", the start time in the user's locale. */
export const startTime = (meeting: MeetingDto) =>
  new Date(meeting.started_at_ms).toLocaleTimeString(language(), { hour: "2-digit", minute: "2-digit" });

/** "08:02 · 12 min" for a finished meeting, "08:02 · in progress" while recording, the time alone otherwise. */
export function timeAndDuration(meeting: MeetingDto): string {
  const time = startTime(meeting);
  if (meeting.status === "recording") return `${time} · ${t().format.inProgress}`;
  if (meeting.ended_at_ms === null || meeting.ended_at_ms < meeting.started_at_ms) return time;
  const line = `${time} · ${durationLabel(meeting.ended_at_ms - meeting.started_at_ms)}`;
  return meeting.preparation ? `${line} · ${preparationLabel(meeting.preparation)}` : line;
}

/** A sidebar row's second line: "12 min · 3 decisions · 2 actions", or what the meeting is doing now. */
export function meetingSubtitle(meeting: MeetingDto, note: RowNote, digest: Digest | undefined): string {
  if (meeting.status === "recording") return t().format.inProgress;
  if (meeting.preparation) return preparationLabel(meeting.preparation);
  const parts: string[] = [];
  if (meeting.ended_at_ms !== null && meeting.ended_at_ms >= meeting.started_at_ms) {
    parts.push(durationLabel(meeting.ended_at_ms - meeting.started_at_ms));
  }
  if (digest && note === "waiting") parts.push(t().format.waiting(digest.waiting));
  else if (note === "review") parts.push(t().format.toReview);
  else if (digest && note === "counts") {
    if (digest.decisions > 0) parts.push(t().format.decisions(digest.decisions));
    if (digest.actions > 0) parts.push(t().format.actions(digest.actions));
  }
  return parts.join(" · ");
}
