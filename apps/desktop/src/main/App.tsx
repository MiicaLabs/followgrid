import { OverlayHost } from "@ui-sdk/solid/overlays";
import { createEffect, createMemo, createSignal, onSettled, Show } from "solid-js";
import type { ActionCardDto, Event } from "@followgrid/protocol-ts";
import { ActionsQueue } from "../actions/ActionsQueue";
import { focusIfLost, focusLater } from "../components/focusLater";
import { AppToasts, showProblem } from "../components/Toasts";
import { useDaemonEvents } from "../events";
import { FirstRun } from "../home/FirstRun";
import { Home } from "../home/Home";
import { ModelSuggestion } from "../home/ModelSuggestion";
import { errorMessage, listActionCards, subscribePlay, takeDestination } from "../ipc";
import type { PlayStart } from "../meeting/createPlayer";
import { MeetingDetail, type MeetingTab } from "../meeting/MeetingDetail";
import { Onboarding, needsOnboarding } from "../onboarding/Onboarding";
import { createRecording } from "../recording/createRecording";
import { RecordControls, type RecordProps } from "../recording/RecordControls";
import { commandProblem, warningProblem } from "../rules/problems";
import { Settings, type SettingsTab } from "../settings/Settings";
import { createMeetings } from "../sidebar/createMeetings";
import { createSearch } from "../sidebar/createSearch";
import { dayGroups, resultGroups } from "../sidebar/meetingGroups";
import { ListFailure, Sidebar, SidebarToggles } from "../sidebar/Sidebar";
import { store, stored } from "../storage";
import { followFullscreen, listenShortcuts } from "./windowEvents";
import "./main.css";

const COLLAPSED_KEY = "followgrid.sidebarCollapsed";
const SEARCH_FIELD = ".sidebar input[type=search]";

export function App() {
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
  const [cards, setCards] = createSignal<ActionCardDto[]>([]);
  const [tab, setTab] = createSignal<MeetingTab>("notes");
  const [searchOpen, setSearchOpen] = createSignal(false);
  const [collapsed, setCollapsed] = createSignal(stored(COLLAPSED_KEY) === "1");
  const meetings = createMeetings();
  // A failed command is said once in a toast; a repeat of the same failure updates that toast.
  const fail = (failure: unknown) => showProblem(commandProblem(errorMessage(failure)));
  const recording = createRecording(fail);
  const search = createSearch(() => void refreshMeetings());
  // Set by a play link and cleared when the user picks a meeting by hand.
  const [start, setStart] = createSignal<PlayStart | null>(null);

  const titles = createMemo(() => new Map(meetings.recent().map((meeting) => [meeting.id, meeting.title])));
  const titleOf = (id: string) => titles().get(id) ?? search.titles().get(id) ?? id;

  const firstRun = () =>
    meetings.loaded() &&
    !meetings.failed() &&
    meetings.recent().length === 0 &&
    recording.meeting() === null &&
    selected() === null &&
    !settingsOpen() &&
    !queueOpen();

  const groups = createMemo(() =>
    search.active()
      ? resultGroups(search.results(), meetings.recent())
      : dayGroups(meetings.recent(), (meeting) => meetings.row(meeting, recording.paused())),
  );
  const noneFound = () => search.active() && search.results() !== null && !search.failed() && groups().length === 0;

  const refreshMeetings = async () => {
    const list = await meetings.read();
    if (list) await recording.read(list.find((meeting) => meeting.status === "recording")?.id ?? null);
  };

  // The button leaves with the failure: a keyboard user goes on from the list.
  const retryMeetings = async () => {
    await refreshMeetings();
    focusIfLost(collapsed() ? ".sidebar-reveal .sidebar-toggle" : ".sidebar .meeting", ".sidebar-toggle");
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
    store(COLLAPSED_KEY, value ? "1" : "0");
    // What held the focus goes away with the sidebar or its header: the other toggle takes it.
    if (document.activeElement?.closest(".sidebar, .sidebar-reveal")) {
      focusLater(`${value ? ".sidebar-reveal" : ".sidebar"} .sidebar-toggle`);
    }
  };

  // The field appears on the next render, so it takes focus after it.
  const openSearch = () => {
    setSidebarCollapsed(false);
    setSearchOpen(true);
    focusLater(SEARCH_FIELD);
  };

  // Closing the field also clears the search, so the list comes back whole.
  const toggleSearch = () => {
    if (!searchOpen() && search.query() === "") return openSearch();
    // Escape takes the field away with the focus in it: the button that opens it takes it back.
    if (document.activeElement?.closest(".nav-search")) focusLater(".sidebar .sidebar-top button");
    setSearchOpen(false);
    search.type("");
  };

  const select = (id: string) => {
    setStart(null);
    setTab("notes");
    open(id);
  };

  const newRecording = async () => {
    const id = await recording.start();
    if (id === null) return;
    void refreshMeetings();
    select(id);
  };

  // The page's start button leaves with the first meeting: a keyboard user goes on to the live controls.
  const recordFirst = async (event: MouseEvent) => {
    const keyboard = event.detail === 0;
    await newRecording();
    if (keyboard) focusLater(`${collapsed() ? ".sidebar-reveal" : ".sidebar"} .live-head`);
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
    search.forget(id);
    void refreshMeetings();
  };

  // The button leaves with the failure: a keyboard user goes back to the field.
  const retrySearch = async () => {
    await search.again();
    focusIfLost(SEARCH_FIELD);
  };

  const clearSearch = () => {
    search.type("");
    openSearch();
  };

  followFullscreen();
  listenShortcuts({ search: openSearch, settings: () => openSettings("general") });
  onSettled(() => {
    void needsOnboarding().then(setOnboarding);
    void refreshMeetings();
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
    };
  });

  // A call started or stopped anywhere, the popover included, opens here unless Settings are open.
  const focus = (id: string) => {
    if (!settingsOpen()) select(id);
  };

  useDaemonEvents((event: Event) => {
    recording.follow(event);
    if (event.type === "meeting_started") {
      void refreshMeetings();
      focus(event.meeting_id);
    }
    if (event.type === "meeting_stopped") {
      void search.again();
      focus(event.meeting_id);
    }
    if (event.type === "meeting_updated") void refreshMeetings();
    if (event.type === "action_state_changed") {
      setQueueTick((n) => n + 1);
      const open = selected();
      if (open !== null) void loadCards(open);
      meetings.recount(open);
    }
    if (event.type === "warning" && !recording.inCard(event)) {
      showProblem(warningProblem(event.code, event.message), () => openSettings("ai"));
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
      const ready = meetings.recent().find((meeting) => meeting.id === id)?.summary_state === "done";
      return tab() === "notes" && ready ? id : null;
    },
    (id) => {
      if (id !== null) meetings.review(id);
    },
  );

  const upsertCard = (card: ActionCardDto) =>
    setCards((current) => [...current.filter((existing) => existing.id !== card.id), card]);

  /** The start button and the live card, in the sidebar or at the top of the window. */
  const record: RecordProps = {
    get liveMeeting() {
      return recording.meeting();
    },
    get livePaused() {
      return recording.paused();
    },
    get liveElapsedMs() {
      return recording.elapsedMs();
    },
    get liveWarning() {
      return recording.warning();
    },
    get noStart() {
      return firstRun();
    },
    onTogglePause: recording.togglePause,
    onStop: recording.stop,
    onSelect: select,
    onNewRecording: () => void newRecording(),
  };

  return (
    <>
      <Show when={onboarding() !== null}>
        <Show when={!onboarding()} fallback={<Onboarding onDone={() => setOnboarding(false)} />}>
          <div class="layout" data-collapsed={collapsed() ? "" : undefined} data-live={recording.meeting() ? "" : undefined}>
            <div class="titlebar-drag" data-tauri-drag-region />
            <Sidebar
              {...record}
              query={search.query()}
              onQuery={search.type}
              searchOpen={searchOpen()}
              onToggleSearch={toggleSearch}
              groups={groups()}
              selected={settingsOpen() || queueOpen() ? null : selected()}
              pending={search.active() ? search.results() === null : !meetings.loaded()}
              onRetryList={meetings.failed() ? () => void retryMeetings() : undefined}
              onRetrySearch={search.failed() && search.active() ? () => void retrySearch() : undefined}
              queueOpen={queueOpen() && !settingsOpen()}
              waiting={meetings.waitingCount()}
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
                <RecordControls {...record} />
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
                fallback={<Settings meetingLive={recording.meeting() !== null} initialTab={settingsTab()} />}
              >
                <Show when={!queueOpen()} fallback={
                  <ActionsQueue
                    meetings={meetings.waiting()}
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
                      when={meetings.failed()}
                      fallback={
                        <Show when={meetings.loaded() && !firstRun()}>
                          <Home
                            noneFound={noneFound()}
                            latest={meetings.recent()[0]}
                            sidebarHidden={collapsed()}
                            onClearSearch={clearSearch}
                            onOpen={select}
                          />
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
                      meeting={meetings.recent().find((meeting) => meeting.id === id) ?? null}
                      paused={recording.paused()}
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
