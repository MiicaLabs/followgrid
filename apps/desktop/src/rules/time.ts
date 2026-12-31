/** `m:ss`, or `h:mm:ss` from an hour on, for an offset in milliseconds. */
export function clock(ms: number): string {
  const total = Math.max(0, Math.floor(ms / 1000));
  const seconds = String(total % 60).padStart(2, "0");
  const minutes = Math.floor(total / 60) % 60;
  const hours = Math.floor(total / 3600);
  return hours > 0
    ? `${hours}:${String(minutes).padStart(2, "0")}:${seconds}`
    : `${minutes}:${seconds}`;
}

/** "Saturday 5 December", with the year only when it is not the current one. */
export function fullDate(ms: number, now: number, locale: string): string {
  const sameYear = new Date(ms).getFullYear() === new Date(now).getFullYear();
  const text = new Date(ms).toLocaleDateString(locale, {
    weekday: "long",
    day: "numeric",
    month: "long",
    year: sameYear ? undefined : "numeric",
  });
  return sentenceCase(text);
}

/** French dates start in lower case. */
export const sentenceCase = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
