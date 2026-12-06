const REVIEWED = "followgrid.reviewed";
const SINCE = "followgrid.reviewedSince";

/** Where the marker lives; the webview's local storage in the app. */
export type Store = Pick<Storage, "getItem" | "setItem">;

function ids(store: Store): string[] {
  try {
    const parsed: unknown = JSON.parse(store.getItem(REVIEWED) ?? "[]");
    return Array.isArray(parsed) ? parsed.filter((id): id is string => typeof id === "string") : [];
  } catch {
    return [];
  }
}

/** The date of the first run of this build: meetings that ended before it never ask for a review. */
export function baseline(store: Store, now = Date.now()): number {
  const stored = Number(store.getItem(SINCE));
  if (Number.isFinite(stored) && stored > 0) return stored;
  store.setItem(SINCE, String(now));
  return now;
}

/**
 * A ready summary of a meeting that ended after the baseline needs review until its Notes tab is opened.
 * A store that fails reads as reviewed, so no row claims a review it cannot track.
 */
export function needsReview(store: Store, meeting: { id: string; ended_at_ms: number | null }, now = Date.now()): boolean {
  try {
    if (meeting.ended_at_ms === null || meeting.ended_at_ms < baseline(store, now)) return false;
    return !ids(store).includes(meeting.id);
  } catch {
    return false;
  }
}

export function markReviewed(store: Store, meetingId: string): void {
  try {
    const current = ids(store);
    if (!current.includes(meetingId)) store.setItem(REVIEWED, JSON.stringify([...current, meetingId]));
  } catch {
    // A full or blocked store only means the row keeps asking for a review.
  }
}
