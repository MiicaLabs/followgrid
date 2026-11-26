import { InvalidPlayLinkError } from "./errors";

export interface PlayLink {
  meetingId: string;
  seconds: number;
}

const MEETING_ID = /^[A-Za-z0-9_-]{1,64}$/;
// Canonical form only (no leading zeros, no extra params) so build/parse roundtrip exactly.
const PLAY_LINK = /^followgrid:\/\/play\/([A-Za-z0-9_-]{1,64})\?t=(0|[1-9][0-9]*)$/;

export function isValidMeetingId(value: unknown): value is string {
  return typeof value === "string" && MEETING_ID.test(value);
}

export function isValidSeconds(value: unknown): value is number {
  return typeof value === "number" && Number.isSafeInteger(value) && value >= 0;
}

export function buildPlayLink(meetingId: string, seconds: number): string {
  if (!isValidMeetingId(meetingId)) {
    throw new InvalidPlayLinkError("meetingId must match [A-Za-z0-9_-]{1,64}");
  }
  if (!isValidSeconds(seconds)) {
    throw new InvalidPlayLinkError("seconds must be a non-negative integer");
  }
  return `followgrid://play/${meetingId}?t=${seconds}`;
}

/** Returns null for anything that is not a well-formed play link. */
export function parsePlayLink(url: string): PlayLink | null {
  const match = PLAY_LINK.exec(url);
  if (!match) return null;
  const meetingId = match[1];
  const seconds = Number(match[2]);
  if (meetingId === undefined || !isValidSeconds(seconds)) return null;
  return { meetingId, seconds };
}

/** `mm:ss`, or `h:mm:ss` once past one hour. */
export function formatTimestamp(seconds: number): string {
  const h = Math.floor(seconds / 3600);
  const m = Math.floor((seconds % 3600) / 60);
  const s = seconds % 60;
  const ss = String(s).padStart(2, "0");
  if (h > 0) return `${h}:${String(m).padStart(2, "0")}:${ss}`;
  return `${String(m).padStart(2, "0")}:${ss}`;
}
