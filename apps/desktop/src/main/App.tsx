import { createEffect, createMemo, createSignal, onSettled, Show } from "solid-js";
import type { ActionCardDto, Event } from "@followgrid/protocol-ts";
import { ActionsQueue } from "../actions/ActionsQueue";
import { LAYOUT, PANE, TITLEBAR_DRAG } from "../components/pane";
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
import { createSearch } from "../search/createSearch";
import { type FoundRow, foundRows, latestRows } from "../search/foundRows";
import { SearchDialog } from "../search/SearchDialog";
import { dayGroups } from "../sidebar/meetingGroups";
import { Sidebar } from "../sidebar/Sidebar";
import { HiddenSidebarHeader } from "../sidebar/SidebarHeader";
import { store, stored } from "../storage";
import { followFullscreen, listenShortcuts } from "./windowEvents";
import "./main.css";

const COLLAPSED_KEY = "followgrid.sidebarCollapsed";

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
  const search = createSearch();
  // Set by a play link and cleared when the user picks a meeting by hand.
  const [start, setStart] = createSignal<PlayStart | null>(null);

  const titles = createMemo(() => new Map(meetings.recent().map((meeting) => [meeting.id, meeting.title])));
  const titleOf = (id: string) => titles().get(id) ?? search.titles().get(id) ?? id;

  /** What the pane shows; null for the selected meeting. */
  const page = () => {
    if (settingsOpen()) return "settings";
    if (queueOpen()) return "queue";
    return selected() === null ? "home" : null;
  };

  const firstRun = () =>
    page() === "home" &&
    meetings.loaded() &&
    !meetings.failed() &&
    meetings.recent().length === 0 &&
    recording.meeting() === null;

  const groups = createMemo(() =>
    dayGroups(meetings.recent(), (meeting) => meetings.row(meeting, recording.paused())),
  );
  const found = createMemo(() => {
    if (!search.active()) return meetings.loaded() ? latestRows(meetings.recent()) : null;
    const results = search.results();
    return results && foundRows(results, meetings.recent());
  });

  const refreshMeetings = async () => {
    const list = await meetings.read();
    if (list) await recording.read(list.find((meeting) => meeting.status === "recording")?.id ?? null);
  };

  // The button leaves with the failure: a keyboard user goes on from the list.
  const retryMeetings = async () => {
    await refreshMeetings();
    focusIfLost(collapsed() ? ".sidebar-reveal .sidebar-toggle" : ".sidebar .meeting", ".sidebar-toggle");
  };

  const retryList = () => (meetings.failed() ? () => void retryMeetings() : undefined);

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

  // Not over another dialog, nor over the welcome screens. Each search starts from an empty field.
  const openSearch = () => {
    if (onboarding() !== false || document.querySelector("[role$=dialog][data-open]")) return;
    search.type("");
    setSearchOpen(true);
  };

  const select = (id: string) => {
    setStart(null);
    setTab("notes");
    open(id);
  };

  /** Opens a meeting and plays it from there. */
  const play = (id: string, ms: number) => {
    setStart({ id, ms });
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
      play(to.meeting_id, to.seconds * 1000);
    } catch (failure) {
      fail(failure);
    }
  };

  const onDeleted = (id: string) => {
    setSelected(null);
    setCards((current) => current.filter((card) => card.meeting_id !== id));
    void refreshMeetings();
  };

  // The button leaves with the failure: a keyboard user goes back to the field.
  const retrySearch = async () => {
    await search.again();
    focusIfLost("[role=dialog] input[type=search]");
  };

  // Words found in the transcript open it on their line.
  const openFound = ({ id, atMs }: FoundRow) => {
    setSearchOpen(false);
    select(id);
    if (atMs === null) return;
    setStart({ id, ms: atMs, quiet: true });
    setTab("transcription");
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

  const openHome = () => {
    setSettingsOpen(false);
    setQueueOpen(false);
    setSelected(null);
  };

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
    get liveStopping() {
      return recording.stopping();
    },
    get liveElapsedMs() {
      return recording.elapsedMs();
    },
    get liveWarning() {
      return page() === null && selected() === recording.meeting() ? null : recording.warning();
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
          <div class={LAYOUT} data-collapsed={collapsed() ? "" : undefined} data-live={recording.meeting() ? "" : undefined}>
            <div class={TITLEBAR_DRAG} data-tauri-drag-region />
            <Sidebar
              {...record}
              onSearch={openSearch}
              groups={groups()}
              page={page()}
              onOpenHome={openHome}
              selected={page() === null ? selected() : null}
              onSeen={meetings.readShare}
              pending={!meetings.loaded() || meetings.failed()}
              onRetryList={page() === "home" ? undefined : retryList()}
              waiting={meetings.waitingCount()}
              onOpenWaiting={openWaiting}
              onCollapse={() => setSidebarCollapsed(true)}
              onOpenSettings={() => openSettings("general")}
            />

            <Show when={collapsed()}>
              <HiddenSidebarHeader onSearch={openSearch} onToggle={() => setSidebarCollapsed(false)}>
                <RecordControls {...record} inline />
              </HiddenSidebarHeader>
            </Show>

            <main class={PANE}>
              <Show when={firstRun()}>
                <FirstRun onRecord={(event) => void recordFirst(event)} />
              </Show>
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
                    <Show when={(meetings.loaded() || meetings.failed()) && !firstRun()}>
                      <Home
                        meetings={meetings.recent()}
                        digests={meetings.digests()}
                        liveMs={recording.meeting() === null ? null : recording.elapsedMs()}
                        paused={recording.paused()}
                        onRetryList={retryList()}
                        onRecord={(event) => void recordFirst(event)}
                        onOpenLive={() => select(recording.meeting()!)}
                        onOpen={select}
                        onPlay={play}
                      />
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
                      live={recording.meeting() === id ? recording : null}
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
              {/* Hidden, not unmounted, off the home screen: unmounting would drop its download queue. */}
              <div hidden={page() !== "home"} class={`mx-auto w-full ${firstRun() ? "mb-auto max-w-141" : "max-w-225"}`}>
                <ModelSuggestion shown={page() === "home"} />
              </div>
            </main>
          </div>
          <SearchDialog
            open={searchOpen()}
            query={search.query()}
            rows={found()}
            onRetry={search.failed() && search.active() ? () => void retrySearch() : undefined}
            onQuery={search.type}
            onOpen={openFound}
            onClose={() => setSearchOpen(false)}
          />
        </Show>
      </Show>
      <AppToasts />
    </>
  );
}
