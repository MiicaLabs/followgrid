import { Button } from "@ui-sdk/solid/button";
import { Input } from "@ui-sdk/solid/input";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { OverlayHost } from "@ui-sdk/solid/overlays";
import { createMemo, createSignal, For, onSettled, Show } from "solid-js";
import type { ActionCardDto, Event, MeetingDto, SearchHitDto, Warning } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { dispatchExpecting, errorMessage, listActionCards, listMeetings } from "../ipc";
import { warningText } from "../warnings";
import { MeetingDetail } from "./MeetingDetail";
import "./main.css";

const SEARCH_LIMIT = 50;
const MEETINGS_LIMIT = 100;
const SEARCH_DEBOUNCE_MS = 250;

interface MeetingRow {
  id: string;
  label: string;
  detail: string;
}

export function App() {
  const [hits, setHits] = createSignal<SearchHitDto[]>([]);
  const [query, setQuery] = createSignal("");
  const [selected, setSelected] = createSignal<string | null>(null);
  const [liveMeeting, setLiveMeeting] = createSignal<string | null>(null);
  const [recent, setRecent] = createSignal<MeetingDto[]>([]);
  const [cards, setCards] = createSignal<ActionCardDto[]>([]);
  const [warning, setWarning] = createSignal<Warning | null>(null);
  const [error, setError] = createSignal<string | null>(null);

  // With no query the sidebar lists recent meetings; otherwise the distinct hits of the search.
  const meetings = createMemo<MeetingRow[]>(() => {
    if (query().trim() === "") {
      return recent().map((meeting) => ({
        id: meeting.id,
        label: meeting.title,
        detail: new Date(meeting.started_at_ms).toLocaleString(),
      }));
    }
    const seen = new Set<string>();
    const rows: MeetingRow[] = [];
    for (const hit of hits()) {
      if (seen.has(hit.meeting_id)) continue;
      seen.add(hit.meeting_id);
      rows.push({ id: hit.meeting_id, label: hit.meeting_id, detail: hit.snippet });
    }
    return rows;
  });

  const refreshMeetings = async () => {
    try {
      setRecent(await listMeetings(MEETINGS_LIMIT));
      setError(null);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const loadCards = async (id: string) => {
    try {
      const fetched = await listActionCards(id);
      setCards((current) => [...current.filter((card) => card.meeting_id !== id), ...fetched]);
      setError(null);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const select = (id: string) => {
    setSelected(id);
    void loadCards(id);
  };

  const onDeleted = (id: string) => {
    setSelected(null);
    setCards((current) => current.filter((card) => card.meeting_id !== id));
    setHits((current) => current.filter((hit) => hit.meeting_id !== id));
    void refreshMeetings();
  };

  const runSearch = async (text: string) => {
    if (text.trim() === "") {
      setHits([]);
      void refreshMeetings();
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
    void refreshMeetings();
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
    if (event.type === "meeting_started") {
      setLiveMeeting(event.meeting_id);
      void refreshMeetings();
    }
    if (event.type === "meeting_stopped") {
      setLiveMeeting(null);
      void runSearch(query());
    }
    if (event.type === "action_state_changed") {
      const open = selected();
      if (open !== null) void loadCards(open);
    }
    if (event.type === "warning") setWarning({ code: event.code, message: event.message });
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
            <Button class="meeting live" onClick={() => select(id())}>
              Recording in progress
            </Button>
          )}
        </Show>
        <ul class="meetings">
          <For each={meetings()} fallback={<li class="empty">{query().trim() ? "No meetings found" : "No meetings yet"}</li>}>
            {(meeting) => (
              <li>
                <Button
                  class="meeting"
                  data-selected={selected() === meeting.id ? "" : undefined}
                  onClick={() => select(meeting.id)}
                >
                  <span class="meeting-id">{meeting.label}</span>
                  <span class="meeting-snippet">{meeting.detail}</span>
                </Button>
              </li>
            )}
          </For>
        </ul>
        <Show when={warning()}>
          {(current) => (
            <p class="warning" role="status">
              {warningText(current())}
            </p>
          )}
        </Show>
        <Show when={error()}>{(message) => <p class="error">{message()}</p>}</Show>
      </nav>

      <main class="detail">
        <Show when={selected()} keyed fallback={<p class="empty">Select a meeting</p>}>
          {(id) => (
            <MeetingDetail
              meetingId={id}
              cards={cards().filter((card) => card.meeting_id === id)}
              onCard={upsertCard}
              onDeleted={onDeleted}
            />
          )}
        </Show>
      </main>
      <OverlayHost />
    </div>
  );
}
