import type { MeetingDto, SearchHitDto } from "@followgrid/protocol-ts";
import { displayTitle } from "../rules/format";
import { groupLabel } from "./rowText";
import { type Piece, snippetPieces } from "../search/snippet";

export interface MeetingRow {
  id: string;
  label: string;
  /** The start time at the right of the title. */
  time?: string;
  /** The second line, or the passage a search found. */
  detail: string | Piece[];
  /** The meeting is being recorded. */
  recording?: boolean;
  /** Progress of the three preparation steps, 0 to 1 each, while the meeting is prepared. */
  preparing?: [number, number, number];
}

/** Rows under one day heading; a null label means no heading (search results). */
export interface MeetingGroup {
  label: string | null;
  rows: MeetingRow[];
}

/** The hits of a search, with its words. */
export interface SearchResults {
  query: string;
  hits: SearchHitDto[];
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

/** One row per meeting found, on its best passage. The daemon also matches titles and notes, in every meeting. */
export function resultGroups(results: SearchResults | null, recent: MeetingDto[]): MeetingGroup[] {
  const seen = new Set<string>();
  const rows: MeetingRow[] = [];
  for (const hit of results?.hits ?? []) {
    if (seen.has(hit.meeting_id)) continue;
    seen.add(hit.meeting_id);
    // A passage found by meaning holds no matching word: its brackets are all its own.
    const words = hit.source_type === "semantic" ? "" : results!.query;
    // A result shows no date: a default title takes it along, when the meeting is in the recent list.
    const started = recent.find((meeting) => meeting.id === hit.meeting_id)?.started_at_ms;
    const label = started === undefined ? hit.title : displayTitle(hit.title, started);
    rows.push({ id: hit.meeting_id, label, detail: snippetPieces(hit.snippet, words) });
  }
  return rows.length > 0 ? [{ label: null, rows }] : [];
}
