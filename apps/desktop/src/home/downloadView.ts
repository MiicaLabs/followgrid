/** Where a download stood when it was first heard from. */
export interface DownloadStart {
  at_ms: number;
  bytes: number;
}

/** Whole minutes left at the average speed since `start`, at least 1; `null` until that speed means something. */
export function minutesLeft(start: DownloadStart, done: number, total: number, now_ms: number): number | null {
  const elapsed = now_ms - start.at_ms;
  if (elapsed < 2_000 || done <= start.bytes) return null;
  return Math.max(1, Math.ceil(((total - done) / (done - start.bytes)) * (elapsed / 60_000)));
}
