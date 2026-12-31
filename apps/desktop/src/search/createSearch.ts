import { createSignal, onSettled } from "solid-js";
import { dispatchExpecting } from "../ipc";
import type { SearchResults } from "../sidebar/meetingGroups";

const SEARCH_LIMIT = 50;
const SEARCH_DEBOUNCE_MS = 250;

/** The search of the meetings as it is typed; `onEmpty` runs when there is nothing left to search. */
export function createSearch(onEmpty: () => void) {
  const [query, setQuery] = createSignal("");
  // The hits of the last search that answered; null while there is none.
  const [results, setResults] = createSignal<SearchResults | null>(null);
  // The search of the text in the field failed: the list says so, in place of results.
  const [failed, setFailed] = createSignal(false);
  // Titles seen in search results, for meetings older than the recent list.
  const [titles, setTitles] = createSignal(new Map<string, string>());

  const run = async (text: string) => {
    if (text.trim() === "") {
      setResults(null);
      setFailed(false);
      onEmpty();
      return;
    }
    try {
      const reply = await dispatchExpecting({ type: "search_meetings", query: text, limit: SEARCH_LIMIT }, "search_hits");
      // A slower, older search must not replace a newer one.
      if (text !== query()) return;
      setResults({ query: text, hits: reply.data });
      setFailed(false);
      setTitles((current) => new Map([...current, ...reply.data.map((hit): [string, string] => [hit.meeting_id, hit.title])]));
    } catch {
      if (text !== query()) return;
      setResults({ query: text, hits: [] });
      setFailed(true);
    }
  };

  let timer: ReturnType<typeof setTimeout> | undefined;
  const type = (value: string) => {
    setQuery(value);
    clearTimeout(timer);
    timer = setTimeout(() => void run(value), SEARCH_DEBOUNCE_MS);
  };
  onSettled(() => () => clearTimeout(timer));

  return {
    query,
    /** Words are being searched, so the list shows results. */
    active: () => query().trim() !== "",
    results,
    failed,
    titles,
    type,
    again: () => run(query()),
    /** Takes a deleted meeting out of the results. */
    forget: (id: string) =>
      setResults((current) => current && { ...current, hits: current.hits.filter((hit) => hit.meeting_id !== id) }),
  };
}
