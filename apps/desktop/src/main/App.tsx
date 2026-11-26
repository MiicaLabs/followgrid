import { Button } from "@ui-sdk/solid/button";
import { Input } from "@ui-sdk/solid/input";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { createMemo, createSignal, For, onSettled, Show } from "solid-js";
import type { ActionCardDto, Event, SearchHitDto } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { dispatchExpecting, errorMessage } from "../ipc";
import { MeetingDetail } from "./MeetingDetail";
import "./main.css";

const SEARCH_LIMIT = 50;
const SEARCH_DEBOUNCE_MS = 250;

interface MeetingRow {
  id: string;
  snippet: string;
}

export function App() {
  const [hits, setHits] = createSignal<SearchHitDto[]>([]);
  const [query, setQuery] = createSignal("");
  const [selected, setSelected] = createSignal<string | null>(null);
  const [liveMeeting, setLiveMeeting] = createSignal<string | null>(null);
  const [cards, setCards] = createSignal<ActionCardDto[]>([]);
  const [error, setError] = createSignal<string | null>(null);

  // The protocol has no "list meetings" command: meetings are the distinct hits of a search.
  const meetings = createMemo<MeetingRow[]>(() => {
    const seen = new Set<string>();
    const rows: MeetingRow[] = [];
    for (const hit of hits()) {
      if (seen.has(hit.meeting_id)) continue;
      seen.add(hit.meeting_id);
      rows.push({ id: hit.meeting_id, snippet: hit.snippet });
    }
    return rows;
  });

  const runSearch = async (text: string) => {
    if (text.trim() === "") {
      setHits([]);
      setError(null);
      return;
    }
    try {
      const reply = await dispatchExpecting(
        { type: "search_meetings", query: text, limit: SEARCH_LIMIT },
        "search_hits",
      );
      setHits(reply.data);
      setError(null);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  let timer: ReturnType<typeof setTimeout> | undefined;
  const onQuery = (value: string) => {
    setQuery(value);
    clearTimeout(timer);
    timer = setTimeout(() => void runSearch(value), SEARCH_DEBOUNCE_MS);
  };

  onSettled(() => {
    const closeOnShortcut = (event: KeyboardEvent) => {
      if ((event.metaKey || event.ctrlKey) && event.key === "w") void getCurrentWindow().close();
    };
    window.addEventListener("keydown", closeOnShortcut);
    return () => {
      clearTimeout(timer);
      window.removeEventListener("keydown", closeOnShortcut);
    };
  });

  useDaemonEvents((event: Event) => {
    if (event.type === "meeting_started") setLiveMeeting(event.meeting_id);
    if (event.type === "meeting_stopped") {
      setLiveMeeting(null);
      void runSearch(query());
    }
  });

  const upsertCard = (card: ActionCardDto) =>
    setCards((current) => [...current.filter((existing) => existing.id !== card.id), card]);

  return (
    <div class="layout">
      <nav class="sidebar" aria-label="Meetings">
        <Input
          type="search"
          class="search"
          aria-label="Search meetings"
          placeholder="Search meetings"
          value={query()}
          onValueChange={onQuery}
        />
        <Show when={liveMeeting()}>
          {(id) => (
            <Button class="meeting live" onClick={() => setSelected(id())}>
              Recording in progress
            </Button>
          )}
        </Show>
        <ul class="meetings">
          <For each={meetings()} fallback={<li class="empty">{query().trim() ? "No meetings found" : "Search to find meetings"}</li>}>
            {(meeting) => (
              <li>
                <Button
                  class="meeting"
                  data-selected={selected() === meeting.id ? "" : undefined}
                  onClick={() => setSelected(meeting.id)}
                >
                  <span class="meeting-id">{meeting.id}</span>
                  <span class="meeting-snippet">{meeting.snippet}</span>
                </Button>
              </li>
            )}
          </For>
        </ul>
        <Show when={error()}>{(message) => <p class="error">{message()}</p>}</Show>
      </nav>

      <main class="detail">
        <Show when={selected()} keyed fallback={<p class="empty">Select a meeting</p>}>
          {(id) => (
            <MeetingDetail
              meetingId={id}
              cards={cards().filter((card) => card.meeting_id === id)}
              onCard={upsertCard}
            />
          )}
        </Show>
      </main>
    </div>
  );
}
