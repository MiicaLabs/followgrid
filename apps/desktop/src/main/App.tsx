import { t } from "../i18n";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { OverlayHost } from "@ui-sdk/solid/overlays";
import { Button } from "@ui-sdk/solid/button";
import { EmptyPage } from "../components/EmptyPage";
import { AppToasts, showProblem } from "../components/Toasts";
import { createRecordingClock } from "../recording/recordingClock";
import { commandProblem, warningProblem } from "../rules/problems";
import { createEffect, createMemo, createSignal, onSettled, Show } from "solid-js";
import type { ActionCardDto, Event, MeetingDto, SearchHitDto, Warning } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { defaultMeetingTitle, displayTitle, startTime } from "../rules/format";
import { preparationSteps } from "../rules/preparation";
import {
  dispatch,
  dispatchExpecting,
  errorMessage,
  getCapture,
  listActionCards,
  listMeetings,
  subscribePlay,
  takeDestination,
} from "../ipc";
import { Icon } from "../components/Icon";
import {
  ListFailure,
  RecordControls,
  Sidebar,
  SidebarToggles,
  type MeetingGroup,
  type MeetingRow,
} from "../sidebar/Sidebar";
import { rowNote, totalWaiting } from "../sidebar/digest";
import { createDigests } from "../sidebar/digests";
import { ActionsQueue } from "../actions/ActionsQueue";
import { FirstRun } from "../home/FirstRun";
import { MeetingDetail, type MeetingTab, type PlayStart } from "../meeting/MeetingDetail";
import { ModelSuggestion } from "../home/ModelSuggestion";
import { Onboarding, needsOnboarding } from "../onboarding/Onboarding";
import { appStore, markReviewed, needsReview } from "../sidebar/reviewed";
import { Settings, type SettingsTab } from "../settings/Settings";
import { groupLabel, meetingSubtitle } from "../sidebar/rowText";
import { snippetPieces } from "../sidebar/snippet";
import "./main.css";

const SEARCH_LIMIT = 50;
const MEETINGS_LIMIT = 100;
const SEARCH_DEBOUNCE_MS = 250;
const COLLAPSED_KEY = "followgrid.sidebarCollapsed";

const storedCollapsed = () => {
  try {
    return localStorage.getItem(COLLAPSED_KEY) === "1";
  } catch {
    return false;
  }
};

export function App() {
  // The hits of the last search that answered, with its words; null while there is none.
  const [results, setResults] = createSignal<{ query: string; hits: SearchHitDto[] } | null>(null);
  const [query, setQuery] = createSignal("");
  const [selected, setSelected] = createSignal<string | null>(null);
  const [settingsOpen, setSettingsOpen] = createSignal(false);
  const [settingsTab, setSettingsTab] = createSignal<SettingsTab>("general");
  // The queue of every card waiting; `queueTick` makes it read them again.
  const [queueOpen, setQueueOpen] = createSignal(false);
  const [queueTick, setQueueTick] = createSignal(0);
  const openSettings = (tab: SettingsTab) => {
    setSettingsTab(tab);
    setSettingsOpen(true);
  };
  // null until the first permission check answers, so the shell does not flash before the onboarding.
  const [onboarding, setOnboarding] = createSignal<boolean | null>(null);
  const [liveMeeting, setLiveMeeting] = createSignal<string | null>(null);
  const [livePaused, setLivePaused] = createSignal(false);
  const clock = createRecordingClock();
  // A sound that stopped reaching the recording, said in the live card for as long as it lasts.
  const [captureWarning, setCaptureWarning] = createSignal<Warning | null>(null);
  const liveWarning = () => {
    const warning = captureWarning();
    if (!warning) return null;
    const words = t().problems[warningProblem(warning.code, warning.message).id];
    return `${words.title}. ${words.text}`;
  };
  const [recent, setRecent] = createSignal<MeetingDto[]>([]);
  // An empty list only means no meetings once it has been read.
  const [loaded, setLoaded] = createSignal(false);
  const [listFailed, setListFailed] = createSignal(false);
  const [cards, setCards] = createSignal<ActionCardDto[]>([]);
  const [tab, setTab] = createSignal<MeetingTab>("notes");
  // The reviewed ids live in local storage, which is not reactive: this tells the rows to read it again.
  const [reviewedTick, setReviewedTick] = createSignal(0);
  const [searchOpen, setSearchOpen] = createSignal(false);
  const [collapsed, setCollapsed] = createSignal(storedCollapsed());
  const { digests, sync } = createDigests();
  // A failed command is said once in a toast; a repeat of the same failure updates that toast.
  const fail = (failure: unknown) => showProblem(commandProblem(errorMessage(failure)));
  // Set by a play link and cleared when the user picks a meeting by hand.
  const [start, setStart] = createSignal<PlayStart | null>(null);

  // The search of the text in the field failed: the list says so, in place of results.
  const [searchFailed, setSearchFailed] = createSignal(false);

  // Titles seen in search results, for meetings older than the recent list.
  const [found, setFound] = createSignal(new Map<string, string>());
  const titles = createMemo(() => new Map(recent().map((meeting) => [meeting.id, meeting.title])));
  const titleOf = (id: string) => titles().get(id) ?? found().get(id) ?? id;

  const firstRun = () =>
    loaded() &&
    !listFailed() &&
    recent().length === 0 &&
    liveMeeting() === null &&
    selected() === null &&
    !settingsOpen() &&
    !queueOpen();

  const recentRow = (meeting: MeetingDto): MeetingRow => {
    reviewedTick();
    const digest = digests().get(meeting.id);
    const note = rowNote(digest, meeting.summary_state === "done" && needsReview(appStore, meeting));
    return {
      id: meeting.id,
      label: displayTitle(meeting.title),
      time: startTime(meeting),
      detail: meetingSubtitle(meeting, note, digest, livePaused()),
      recording: meeting.status === "recording",
      preparing: meeting.preparation ? preparationSteps(meeting.preparation) : undefined,
    };
  };

  // The daemon matches titles as well as transcripts and notes, so hits cover every meeting.
  // The recent list arrives newest first, so each day's meetings are already adjacent.
  const groups = createMemo<MeetingGroup[]>(() => {
    if (query().trim() === "") {
      const days: MeetingGroup[] = [];
      for (const meeting of recent()) {
        const label = groupLabel(meeting.started_at_ms);
        if (days.at(-1)?.label !== label) days.push({ label, rows: [] });
        days.at(-1)?.rows.push(recentRow(meeting));
      }
      return days;
    }
    const seen = new Set<string>();
    const rows: MeetingRow[] = [];
    const found = results();
    for (const hit of found?.hits ?? []) {
      if (seen.has(hit.meeting_id)) continue;
      seen.add(hit.meeting_id);
      // A passage found by meaning holds no matching word: its brackets are all its own.
      const words = hit.source_type === "semantic" ? "" : found!.query;
      // A result shows no date: a default title takes it along, when the meeting is in the recent list.
      const started = recent().find((meeting) => meeting.id === hit.meeting_id)?.started_at_ms;
      const label = started === undefined ? hit.title : displayTitle(hit.title, started);
      rows.push({ id: hit.meeting_id, label, detail: snippetPieces(hit.snippet, words) });
    }
    return rows.length > 0 ? [{ label: null, rows }] : [];
  });
  const noneFound = () => query().trim() !== "" && results() !== null && !searchFailed() && groups().length === 0;

  const refreshMeetings = async () => {
    let list: MeetingDto[];
    try {
      list = await listMeetings(MEETINGS_LIMIT);
    } catch {
      // Said in the list, which keeps what it already shows.
      setListFailed(true);
      return;
    }
    setRecent(list);
    setLoaded(true);
    setListFailed(false);
    sync(list);
    setLiveMeeting(list.find((meeting) => meeting.status === "recording")?.id ?? null);
    try {
      const capture = await getCapture();
      setLivePaused(capture?.paused ?? false);
      clock.set(capture?.elapsed_ms ?? 0, capture !== null && !capture.paused);
    } catch (failure) {
      fail(failure);
    }
  };

  // The button leaves with the failure: a keyboard user goes on from the list.
  const retryMeetings = async () => {
    await refreshMeetings();
    setTimeout(() => {
      if (document.activeElement !== document.body) return;
      const next = collapsed() ? ".sidebar-reveal .sidebar-toggle" : ".sidebar .meeting";
      (document.querySelector<HTMLElement>(next) ?? document.querySelector<HTMLElement>(".sidebar-toggle"))?.focus();
    }, 0);
  };

  const loadCards = async (id: string) => {
    try {
      const fetched = await listActionCards(id);
      setCards((current) => [...current.filter((card) => card.meeting_id !== id), ...fetched]);
    } catch (failure) {
      fail(failure);
    }
  };

  const open = (id: string) => {
    setQueueOpen(false);
    setSettingsOpen(false);
    setSelected(id);
    void loadCards(id);
  };

  const setSidebarCollapsed = (value: boolean) => {
    setCollapsed(value);
    try {
      localStorage.setItem(COLLAPSED_KEY, value ? "1" : "0");
    } catch {
      // The sidebar still follows the button for this session.
    }
    // What held the focus goes away with the sidebar or its header: the other toggle takes it.
    if (document.activeElement?.closest(".sidebar, .sidebar-reveal")) {
      const twin = value ? ".sidebar-reveal" : ".sidebar";
      setTimeout(() => document.querySelector<HTMLButtonElement>(`${twin} .sidebar-toggle`)?.focus(), 0);
    }
  };

  // The field appears on the next render, so it takes focus after it.
  const openSearch = () => {
    setSidebarCollapsed(false);
    setSearchOpen(true);
    setTimeout(() => document.querySelector<HTMLInputElement>(".sidebar input[type=search]")?.focus(), 0);
  };

  // Closing the field also clears the search, so the list comes back whole.
  const toggleSearch = () => {
    if (!searchOpen() && query() === "") return openSearch();
    // Escape takes the field away with the focus in it: the button that opens it takes it back.
    if (document.activeElement?.closest(".nav-search")) {
      setTimeout(() => document.querySelector<HTMLButtonElement>(".sidebar .sidebar-top button")?.focus(), 0);
    }
    setSearchOpen(false);
    onQuery("");
  };

  const select = (id: string) => {
    setStart(null);
    setTab("notes");
    open(id);
  };

  const controlCapture = async (type: "meeting_pause" | "meeting_stop") => {
    try {
      await dispatch({ type });
    } catch (failure) {
      fail(failure);
    }
  };

  let startInFlight = false;
  const newRecording = async () => {
    if (startInFlight) return;
    startInFlight = true;
    setCaptureWarning(null);
    try {
      const reply = await dispatchExpecting({ type: "meeting_start", title: defaultMeetingTitle() }, "meeting");
      setLiveMeeting(reply.data.id);
      void refreshMeetings();
      select(reply.data.id);
    } catch (failure) {
      fail(failure);
    } finally {
      startInFlight = false;
    }
  };

  // The page's start button leaves with the first meeting: a keyboard user goes on to the live controls.
  const recordFirst = async (event: MouseEvent) => {
    const keyboard = event.detail === 0;
    await newRecording();
    if (!keyboard) return;
    const controls = collapsed() ? ".sidebar-reveal" : ".sidebar";
    setTimeout(() => document.querySelector<HTMLElement>(`${controls} .live-head`)?.focus(), 0);
  };

  const follow = async () => {
    try {
      const to = await takeDestination();
      if (to === null) return;
      if (to.view === "settings") return openSettings("general");
      if (to.view === "meeting") return select(to.meeting_id);
      setStart({ id: to.meeting_id, ms: to.seconds * 1000 });
      open(to.meeting_id);
    } catch (failure) {
      fail(failure);
    }
  };

  const onDeleted = (id: string) => {
    setSelected(null);
    setCards((current) => current.filter((card) => card.meeting_id !== id));
    setResults((current) => current && { ...current, hits: current.hits.filter((hit) => hit.meeting_id !== id) });
    void refreshMeetings();
  };

  const runSearch = async (text: string) => {
    if (text.trim() === "") {
      setResults(null);
      setSearchFailed(false);
      void refreshMeetings();
      return;
    }
    try {
      const reply = await dispatchExpecting(
        { type: "search_meetings", query: text, limit: SEARCH_LIMIT },
        "search_hits",
      );
      // A slower, older search must not replace a newer one.
      if (text !== query()) return;
      setResults({ query: text, hits: reply.data });
      setSearchFailed(false);
      setFound((current) => new Map([...current, ...reply.data.map((hit): [string, string] => [hit.meeting_id, hit.title])]));
    } catch {
      if (text !== query()) return;
      setResults({ query: text, hits: [] });
      setSearchFailed(true);
    }
  };

  // The button leaves with the failure: a keyboard user goes back to the field.
  const retrySearch = async () => {
    await runSearch(query());
    setTimeout(() => {
      if (document.activeElement !== document.body) return;
      document.querySelector<HTMLInputElement>(".sidebar input[type=search]")?.focus();
    }, 0);
  };

  const clearSearch = () => {
    onQuery("");
    openSearch();
  };

  let timer: ReturnType<typeof setTimeout> | undefined;
  const onQuery = (value: string) => {
    setQuery(value);
    clearTimeout(timer);
    timer = setTimeout(() => void runSearch(value), SEARCH_DEBOUNCE_MS);
  };

  onSettled(() => {
    void needsOnboarding().then(setOnboarding);
    // Full screen has no traffic lights, and only changes with the window's size.
    let settle: ReturnType<typeof setTimeout> | undefined;
    const followFullscreen = () => {
      const check = () =>
        void getCurrentWindow()
          .isFullscreen()
          .then((full) => document.documentElement.toggleAttribute("data-fullscreen", full));
      check();
      // macOS can report the old state while it is still animating.
      clearTimeout(settle);
      settle = setTimeout(check, 1000);
    };
    followFullscreen();
    window.addEventListener("resize", followFullscreen);
    void refreshMeetings();
    const closeOnShortcut = (event: KeyboardEvent) => {
      if (!event.metaKey && !event.ctrlKey) return;
      if (event.key === "w") void getCurrentWindow().close();
      if (event.key === "k") {
        event.preventDefault();
        openSearch();
      }
      if (event.key === ",") {
        event.preventDefault();
        openSettings("general");
      }
    };
    window.addEventListener("keydown", closeOnShortcut);
    // What opened this window is waiting; a later request is announced.
    void follow();
    let stopPlay: (() => void) | undefined;
    let closed = false;
    void subscribePlay(() => void follow()).then((unlisten) => {
      if (closed) unlisten();
      else stopPlay = unlisten;
    });
    return () => {
      closed = true;
      stopPlay?.();
      clearTimeout(timer);
      window.removeEventListener("keydown", closeOnShortcut);
      window.removeEventListener("resize", followFullscreen);
      clearTimeout(settle);
    };
  });

  // A call started or stopped anywhere, the popover included, opens here unless Settings are open.
  const focus = (id: string) => {
    if (!settingsOpen()) select(id);
  };

  useDaemonEvents((event: Event) => {
    if (event.type === "meeting_started") {
      setLiveMeeting(event.meeting_id);
      clock.set(0, true);
      void refreshMeetings();
      focus(event.meeting_id);
    }
    if (event.type === "meeting_paused") {
      setLivePaused(event.paused);
      clock.set(clock.recorded(), !event.paused);
      if (!event.paused) setCaptureWarning((warning) => (warning?.code === "capture_resume_failed" ? null : warning));
    }
    if (event.type === "meeting_stopped") {
      setLiveMeeting(null);
      setLivePaused(false);
      setCaptureWarning(null);
      void runSearch(query());
      focus(event.meeting_id);
    }
    if (event.type === "meeting_updated") void refreshMeetings();
    if (event.type === "action_state_changed") {
      setQueueTick((n) => n + 1);
      const open = selected();
      if (open !== null) void loadCards(open);
      // The event names the card, not the meeting: reload the open one and those with cards waiting.
      const waiting = recent().filter((meeting) => (digests().get(meeting.id)?.waiting ?? 0) > 0).map((meeting) => meeting.id);
      sync(recent(), open === null ? waiting : [open, ...waiting]);
    }
    if (event.type === "warning") {
      const problem = warningProblem(event.code, event.message);
      const lasting = event.code.startsWith("capture_") && event.code !== "capture_source_restored";
      if (event.code.startsWith("capture_")) {
        setCaptureWarning(lasting ? { code: event.code, message: event.message } : null);
      }
      // No toast for what the live card on screen already says; a failure keeps its own, with the details.
      const inCard = lasting && problem.tone === "warning" && liveMeeting() !== null;
      if (!inCard) showProblem(problem, () => openSettings("ai"));
    }
  });

  const openWaiting = () => {
    setSettingsOpen(false);
    setQueueOpen(true);
  };

  // Opening the Notes of a meeting with a ready summary is what reviewing it means.
  createEffect(
    () => {
      const id = settingsOpen() ? null : selected();
      const ready = recent().find((meeting) => meeting.id === id)?.summary_state === "done";
      return tab() === "notes" && ready ? id : null;
    },
    (id) => {
      if (id === null) return;
      markReviewed(appStore, id);
      setReviewedTick((n) => n + 1);
    },
  );

  const upsertCard = (card: ActionCardDto) =>
    setCards((current) => [...current.filter((existing) => existing.id !== card.id), card]);

  return (
    <>
      <Show when={onboarding() !== null}>
        <Show when={!onboarding()} fallback={<Onboarding onDone={() => setOnboarding(false)} />}>
          <div class="layout" data-collapsed={collapsed() ? "" : undefined} data-live={liveMeeting() ? "" : undefined}>
            <div class="titlebar-drag" data-tauri-drag-region />
            <Sidebar
              query={query()}
              onQuery={onQuery}
              searchOpen={searchOpen()}
              onToggleSearch={toggleSearch}
              liveMeeting={liveMeeting()}
              livePaused={livePaused()}
              liveElapsedMs={clock.elapsedMs()}
              liveWarning={liveWarning()}
              onTogglePause={() => void controlCapture("meeting_pause")}
              onStop={() => void controlCapture("meeting_stop")}
              groups={groups()}
              selected={settingsOpen() || queueOpen() ? null : selected()}
              noStart={firstRun()}
              pending={query().trim() === "" ? !loaded() : results() === null}
              onRetryList={listFailed() ? () => void retryMeetings() : undefined}
              onRetrySearch={searchFailed() && query().trim() !== "" ? () => void retrySearch() : undefined}
              queueOpen={queueOpen() && !settingsOpen()}
              onSelect={select}
              onNewRecording={() => void newRecording()}
              waiting={totalWaiting(digests())}
              onOpenWaiting={openWaiting}
              onCollapse={() => setSidebarCollapsed(true)}
              settingsOpen={settingsOpen()}
              onOpenSettings={() => openSettings("general")}
            />

            <Show when={collapsed()}>
              <SidebarToggles
                class="sidebar-reveal"
                collapsed
                onSearch={openSearch}
                onToggle={() => setSidebarCollapsed(false)}
              >
                <RecordControls
                  liveMeeting={liveMeeting()}
                  livePaused={livePaused()}
                  liveElapsedMs={clock.elapsedMs()}
                  liveWarning={liveWarning()}
                  onTogglePause={() => void controlCapture("meeting_pause")}
                  onStop={() => void controlCapture("meeting_stop")}
                  onSelect={select}
                  onNewRecording={() => void newRecording()}
                  noStart={firstRun()}
                />
              </SidebarToggles>
            </Show>

            <main class="detail">
              <Show when={firstRun()}>
                <FirstRun onRecord={(event) => void recordFirst(event)} />
              </Show>
              {/* Hidden, not unmounted, off the home screen: unmounting would drop its download queue. */}
              <div hidden={settingsOpen() || selected() !== null}>
                <ModelSuggestion shown={!settingsOpen() && selected() === null} secondary={firstRun()} />
              </div>
              <Show
                when={!settingsOpen()}
                fallback={<Settings meetingLive={liveMeeting() !== null} initialTab={settingsTab()} />}
              >
                <Show when={!queueOpen()} fallback={
                  <ActionsQueue
                    meetings={recent().filter((meeting) => (digests().get(meeting.id)?.waiting ?? 0) > 0)}
                    tick={queueTick()}
                    onOpen={(id) => {
                      select(id);
                      setTab("actions");
                    }}
                  />
                }>
                <Show
                  when={selected()}
                  keyed
                  fallback={
                    // With the sidebar hidden, the page says it: the list is not there to.
                    <Show
                      when={listFailed()}
                      fallback={
                        <Show when={loaded() && !firstRun()}>
                          <Show
                            when={!noneFound()}
                            fallback={
                              <EmptyPage art="search" title={t().sidebar.noneFound} text={t().meeting.noneFound}>
                                <Button onClick={clearSearch}>{t().meeting.clearSearch}</Button>
                              </EmptyPage>
                            }
                          >
                            <Show when={recent()[0]} fallback={<p class="empty">{t().meeting.select}</p>}>
                              {(latest) => (
                                <EmptyPage art="home" text={collapsed() ? t().meeting.resumeHidden : t().meeting.resume}>
                                  <Button onClick={() => select(latest().id)}>
                                    <span class="empty-label">
                                      {t().meeting.openLatest(displayTitle(latest().title, latest().started_at_ms))}
                                    </span>
                                  </Button>
                                </EmptyPage>
                              )}
                            </Show>
                          </Show>
                        </Show>
                      }
                    >
                      <Show when={collapsed()}>
                        <ListFailure class="empty" onRetry={() => void retryMeetings()} />
                      </Show>
                    </Show>
                  }
                >
                  {(id) => (
                    <MeetingDetail
                      meetingId={id}
                      tab={tab()}
                      onTab={setTab}
                      title={titleOf(id)}
                      meeting={recent().find((meeting) => meeting.id === id) ?? null}
                      paused={livePaused()}
                      cards={cards().filter((card) => card.meeting_id === id)}
                      start={start()}
                      onCard={upsertCard}
                      onDeleted={onDeleted}
                      onOpenSettings={(tab = "ai") => openSettings(tab)}
                    />
                  )}
                </Show>
                </Show>
              </Show>
            </main>
          </div>
        </Show>
      </Show>
      <AppToasts />
      <OverlayHost />
    </>
  );
}
