export const NOTE_KINDS = ["decision", "action", "question"] as const;

export type NoteKind = (typeof NOTE_KINDS)[number];

const LEADING_KIND = new RegExp(`^/(${NOTE_KINDS.join("|")})(?:\\s+|$)`, "i");

/**
 * Splits a leading `/decision`, `/action` or `/question` off a quick note. Only a whole word at the
 * very start counts; any other text comes back unchanged with no kind.
 */
export function parseNoteKind(text: string): { kind: NoteKind | null; text: string } {
  const match = LEADING_KIND.exec(text.trimStart());
  const word = match?.[1];
  if (!match || !word) return { kind: null, text };
  return { kind: word.toLowerCase() as NoteKind, text: text.trimStart().slice(match[0].length).trim() };
}
