/** A piece of a search result's line: a matching word, or the text around it. */
export interface Piece {
  text: string;
  match: boolean;
}

/** Words as the search index compares them: no case, no accents. */
const words = (text: string): string[] =>
  text.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? [];

/** Characters kept before the first match, so that it shows within the row's two lines. */
const LEAD = 30;

/**
 * The daemon wraps matches in [ ] and does not escape the text's own brackets: a pair is a match only when
 * every word in it was searched for, so brackets someone wrote stay.
 */
export function snippetPieces(snippet: string, query: string): Piece[] {
  const searched = new Set(words(query));
  const pieces: Piece[] = [];
  let from = 0;
  const plain = (to: number) => {
    if (to > from) pieces.push({ text: snippet.slice(from, to), match: false });
  };
  for (const found of snippet.matchAll(/\[([^[\]]+)\]/g)) {
    const inside = words(found[1]!);
    if (inside.length === 0 || !inside.every((word) => searched.has(word))) continue;
    plain(found.index);
    pieces.push({ text: found[1]!, match: true });
    from = found.index + found[0].length;
  }
  plain(snippet.length);
  const [first, second] = pieces;
  if (second?.match && !first!.match && first!.text.length > LEAD) {
    const end = first!.text.slice(-LEAD);
    first!.text = `…${end.slice(end.indexOf(" ") + 1)}`;
  }
  return pieces;
}
