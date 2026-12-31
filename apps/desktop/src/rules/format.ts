import type { AudioSourceDto, MeetingDto, PreparationDto } from "@followgrid/protocol-ts";
import { language, t } from "../i18n";
import { transcribedPercent } from "./preparation";
import { fullDate, sentenceCase, timeOfDay } from "./time";

/** Midnight at the start of the day. */
export const startOfDay = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);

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
  return `${name} · ${whenLabel(startedAtMs)}`;
}

/** "Yesterday 14:26": when a meeting started, on a line with no other date. */
export const whenLabel = (ms: number) => `${dayLabel(ms)} ${startTime({ started_at_ms: ms })}`;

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

/** "12 min", "1 h 05", or "under a minute". */
export function durationLabel(ms: number): string {
  const minutes = Math.floor(ms / 60_000);
  if (minutes < 1) return t().format.underAMinute;
  if (minutes < 60) return t().format.minutes(minutes);
  return `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, "0")}`;
}

/** How long a finished meeting lasted, in milliseconds; `null` until it ends. */
export function meetingLength({ started_at_ms: start, ended_at_ms: end }: MeetingDto): number | null {
  return end !== null && end >= start ? end - start : null;
}

/** The step under way, short enough for a sidebar row: "Transcribing · 42 %". The time left is on the card. */
export function preparationLabel(preparation: PreparationDto): string {
  if (preparation.stage === "summarizing") return t().format.summarizing;
  if (preparation.stage === "indexing") return t().format.indexing;
  return t().format.preparing(transcribedPercent(preparation));
}

/** What a meeting being recorded is doing. */
export const recordingLabel = (paused: boolean) => (paused ? t().format.paused : t().format.inProgress);

/** "Saturday 5 December · 08:02 · 12 min · Zoom": the line above a meeting's title; no app for a whole-system capture. */
export function meetingMeta(meeting: MeetingDto, paused = false, now = Date.now()): string {
  const length = meetingLength(meeting);
  const duration =
    meeting.status === "recording" ? recordingLabel(paused) : length !== null ? durationLabel(length) : null;
  return [fullDate(meeting.started_at_ms, now, language()), startTime(meeting), duration, meeting.capture_app]
    .filter(Boolean)
    .join(" · ");
}

/** "08:02", the start time in the user's locale. */
export const startTime = (meeting: Pick<MeetingDto, "started_at_ms">) =>
  timeOfDay(meeting.started_at_ms, language());

/** Who a voice belongs to: the microphone is the user, the system's sound the other participants. */
export const speakerLabel = (source: AudioSourceDto) => (source === "mic" ? t().transcript.you : t().transcript.others);

/** "1.6 GB", "480 MB": the size of a model's download. */
export const modelSize = (bytes: number) =>
  bytes >= 1e9
    ? `${(bytes / 1e9).toLocaleString(language(), { maximumFractionDigits: 1 })} ${t().models.gb}`
    : `${Math.round(bytes / 1e6)} ${t().models.mb}`;
