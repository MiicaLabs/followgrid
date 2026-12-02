import type { MeetingDto } from "@followgrid/protocol-ts";

const startOfDay = (ms: number) => new Date(ms).setHours(0, 0, 0, 0);

/** Title given to a meeting started from the app, shared by the popover and the main window. */
export const defaultMeetingTitle = () => `Meeting ${new Date().toLocaleString()}`;

/** "Today", "Yesterday", else a short local date (with the year when it is not this one). */
export function dayLabel(ms: number, now = Date.now()): string {
  const day = startOfDay(ms);
  const today = startOfDay(now);
  if (day === today) return "Today";
  const yesterday = new Date(today);
  yesterday.setDate(yesterday.getDate() - 1);
  if (day === yesterday.getTime()) return "Yesterday";
  const sameYear = new Date(ms).getFullYear() === new Date(now).getFullYear();
  return new Date(ms).toLocaleDateString(undefined, {
    weekday: "short",
    day: "numeric",
    month: "short",
    year: sameYear ? undefined : "numeric",
  });
}

/** "12 min", "1 h 05", or "under a minute". */
export function durationLabel(ms: number): string {
  const minutes = Math.floor(ms / 60_000);
  if (minutes < 1) return "under a minute";
  if (minutes < 60) return `${minutes} min`;
  return `${Math.floor(minutes / 60)} h ${String(minutes % 60).padStart(2, "0")}`;
}

/** "Today, 08:02 · 12 min": the day label ahead of {@link timeAndDuration}. */
export const meetingMeta = (meeting: MeetingDto) =>
  `${dayLabel(meeting.started_at_ms)}, ${timeAndDuration(meeting)}`;

/** "08:02 · 12 min" for a finished meeting, "08:02 · in progress" while recording, the time alone otherwise. */
export function timeAndDuration(meeting: MeetingDto): string {
  const time = new Date(meeting.started_at_ms).toLocaleTimeString(undefined, {
    hour: "2-digit",
    minute: "2-digit",
  });
  if (meeting.status === "recording") return `${time} · in progress`;
  if (meeting.ended_at_ms === null || meeting.ended_at_ms < meeting.started_at_ms) return time;
  return `${time} · ${durationLabel(meeting.ended_at_ms - meeting.started_at_ms)}`;
}
