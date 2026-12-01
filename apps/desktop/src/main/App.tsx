import { getCurrentWindow } from "@tauri-apps/api/window";
import { OverlayHost } from "@ui-sdk/solid/overlays";
import { createMemo, createSignal, onSettled, Show } from "solid-js";
import type { ActionCardDto, Event, MeetingDto, SearchHitDto, Warning } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import {
  dispatchExpecting,
  errorMessage,
  listActionCards,
  listMeetings,
  subscribePlay,
  takePlayLink,
} from "../ipc";
import { Sidebar, type MeetingRow } from "../components/Sidebar";
import { AiSettings } from "./AiSettings";
import { MeetingDetail, type PlayStart } from "./MeetingDetail";
import { PermissionOnboarding } from "./PermissionOnboarding";
import { RetentionSettings } from "./RetentionSettings";
import "./main.css";

const SEARCH_LIMIT = 50;
const MEETINGS_LIMIT = 100;
const SEARCH_DEBOUNCE_MS = 250;

export function App() {
  const [hits, setHits] = createSignal<SearchHitDto[]>([]);
  const [query, setQuery] = createSignal("");
  const [selected, setSelected] = createSignal<string | null>(null);
  const [liveMeeting, setLiveMeeting] = createSignal<string | null>(null);
  const [recent, setRecent] = createSignal<MeetingDto[]>([]);
  const [cards, setCards] = createSignal<ActionCardDto[]>([]);
  const [warning, setWarning] = createSignal<Warning | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  // Set by a play link and cleared when the user picks a meeting by hand.
  const [start, setStart] = createSignal<PlayStart | null>(null);

  // Titles seen in search results, for meetings older than the recent list.
  const [found, setFound] = createSignal(new Map<string, string>());
  const titles = createMemo(() => new Map(recent().map((meeting) => [meeting.id, meeting.title])));
  const titleOf = (id: string) => titles().get(id) ?? found().get(id) ?? id;

  const recentRow = (meeting: MeetingDto): MeetingRow => ({
    id: meeting.id,
    label: meeting.title,
    detail: new Date(meeting.started_at_ms).toLocaleString(),
  });

  // The daemon matches titles as well as transcripts and notes, so hits cover every meeting.
  const meetings = createMemo<MeetingRow[]>(() => {
    if (query().trim() === "") return recent().map(recentRow);
    const seen = new Set<string>();
    const rows: MeetingRow[] = [];
    for (const hit of hits()) {
      if (seen.has(hit.meeting_id)) continue;
      seen.add(hit.meeting_id);
      rows.push({ id: hit.meeting_id, label: hit.title, detail: hit.snippet });
    }
    return rows;
  });

  const refreshMeetings = async () => {
    try {
      const list = await listMeetings(MEETINGS_LIMIT);
      setRecent(list);
      setLiveMeeting(list.find((meeting) => meeting.status === "recording")?.id ?? null);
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

  const open = (id: string) => {
    setSelected(id);
    void loadCards(id);
  };

  const select = (id: string) => {
    setStart(null);
    open(id);
  };

  const openPlayLink = async () => {
    try {
      const link = await takePlayLink();
      if (link === null) return;
      setStart({ id: link.meeting_id, ms: link.seconds * 1000 });
      open(link.meeting_id);
    } catch (failure) {
      setError(errorMessage(failure));
    }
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
      setFound((current) => new Map([...current, ...reply.data.map((hit): [string, string] => [hit.meeting_id, hit.title])]));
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
    // A link that opened this window is waiting; one that arrives later is announced.
    void openPlayLink();
    let stopPlay: (() => void) | undefined;
    let closed = false;
    void subscribePlay(() => void openPlayLink()).then((unlisten) => {
      if (closed) unlisten();
      else stopPlay = unlisten;
    });
    return () => {
      closed = true;
      stopPlay?.();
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
      setWarning(null);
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
      <Sidebar
        query={query()}
        onQuery={onQuery}
        liveMeeting={liveMeeting()}
        rows={meetings()}
        selected={selected()}
        onSelect={select}
        warning={warning()}
        error={error()}
      />

      <main class="detail">
        <Show when={selected()} keyed fallback={
            <>
              <p class="empty">Select a meeting</p>
              <PermissionOnboarding meetingLive={liveMeeting() !== null} />
              <RetentionSettings />
              <AiSettings />
            </>
          }>
          {(id) => (
            <MeetingDetail
              meetingId={id}
              title={titleOf(id)}
              cards={cards().filter((card) => card.meeting_id === id)}
              start={start()}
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
