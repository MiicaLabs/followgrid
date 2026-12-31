import type { MeetingDto } from "@followgrid/protocol-ts";
import { groupLabel } from "./rowText";

export interface MeetingRow {
  id: string;
  label: string;
  /** The start time at the right of the title. */
  time?: string;
  /** The second line. */
  detail: string;
  /** The meeting is being recorded. */
  recording?: boolean;
  /** Progress of the three preparation steps, 0 to 1 each, while the meeting is prepared. */
  preparing?: [number, number, number];
}

/** Rows under one day heading. */
export interface MeetingGroup {
  label: string;
  rows: MeetingRow[];
}

/** The recent meetings under their days. They arrive newest first, so each day's are already adjacent. */
export function dayGroups(meetings: MeetingDto[], row: (meeting: MeetingDto) => MeetingRow): MeetingGroup[] {
  const days: MeetingGroup[] = [];
  for (const meeting of meetings) {
    const label = groupLabel(meeting.started_at_ms);
    if (days.at(-1)?.label !== label) days.push({ label, rows: [] });
    days.at(-1)?.rows.push(row(meeting));
  }
  return days;
}
