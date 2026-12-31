import { createSignal } from "solid-js";
import type { MeetingSummaryDto, NoteDto, SegmentDto } from "@followgrid/protocol-ts";
import { errorMessage, getMeetingSummary, listNotes, listSegments } from "../ipc";

/** The summary, the transcript and the notes of one meeting. */
export function createContent(meetingId: () => string) {
  const [summary, setSummary] = createSignal<MeetingSummaryDto | null>(null);
  const [segments, setSegments] = createSignal<SegmentDto[]>([]);
  const [notes, setNotes] = createSignal<NoteDto[]>([]);
  const [error, setError] = createSignal<string | null>(null);
  // Which parts were read at least once: nothing is called missing before that.
  const [read, setRead] = createSignal({ summary: false, segments: false, notes: false });

  /** Each part loads on its own, so a failure in one leaves the others on screen. */
  const load = async () => {
    const [summaryResult, segmentsResult, notesResult] = await Promise.allSettled([
      getMeetingSummary(meetingId()),
      listSegments(meetingId()),
      listNotes(meetingId()),
    ]);
    if (summaryResult.status === "fulfilled") setSummary(summaryResult.value);
    if (segmentsResult.status === "fulfilled") setSegments(segmentsResult.value);
    if (notesResult.status === "fulfilled") setNotes(notesResult.value);
    setRead((before) => ({
      summary: before.summary || summaryResult.status === "fulfilled",
      segments: before.segments || segmentsResult.status === "fulfilled",
      notes: before.notes || notesResult.status === "fulfilled",
    }));
    const failed = [summaryResult, segmentsResult, notesResult].find((r) => r.status === "rejected");
    setError(failed?.status === "rejected" ? errorMessage(failed.reason) : null);
  };

  return {
    summary,
    segments,
    notes,
    error,
    read,
    load,
    /** The notes only: a summary can be offered as soon as something is written. */
    loadNotes: () => void listNotes(meetingId()).then(setNotes, () => undefined),
  };
}
