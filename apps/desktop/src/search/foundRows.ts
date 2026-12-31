import type { MeetingDto, SearchHitDto } from "@followgrid/protocol-ts";
import { displayTitle, whenLabel } from "../rules/format";
import { type Piece, snippetPieces } from "./snippet";

/** One meeting in the search window. */
export interface FoundRow {
  id: string;
  title: string;
  /** The passage found, or when the meeting took place. */
  detail: string | Piece[];
  /** Where the passage is in the recording; null when the words are not in the transcript. */
  atMs: number | null;
}

/** The hits of a search, with its words. */
export interface SearchResults {
  query: string;
  hits: SearchHitDto[];
}

/** Meetings shown before anything is typed. */
const LATEST = 4;

export const latestRows = (recent: MeetingDto[]): FoundRow[] =>
  recent.slice(0, LATEST).map((meeting) => ({
    id: meeting.id,
    title: displayTitle(meeting.title),
    detail: whenLabel(meeting.started_at_ms),
    atMs: null,
  }));

/** One row per meeting found, on its best passage. The daemon also matches titles and notes, in every meeting. */
export function foundRows(results: SearchResults, recent: MeetingDto[]): FoundRow[] {
  const rows = new Map<string, FoundRow>();
  for (const hit of results.hits) {
    if (rows.has(hit.meeting_id)) continue;
    const started = recent.find((meeting) => meeting.id === hit.meeting_id)?.started_at_ms;
    const spoken = hit.source_type === "transcript" || hit.source_type === "semantic";
    // A passage found by meaning holds no matching word: its brackets are all its own.
    const words = hit.source_type === "semantic" ? "" : results.query;
    rows.set(hit.meeting_id, {
      id: hit.meeting_id,
      // A passage shows no date: a default title takes it along, when the meeting is in the recent list.
      title: displayTitle(hit.title, hit.source_type === "title" ? undefined : started),
      detail:
        hit.source_type === "title" && started !== undefined ? whenLabel(started) : snippetPieces(hit.snippet, words),
      atMs: spoken ? hit.timestamp_ms : null,
    });
  }
  return [...rows.values()];
}
