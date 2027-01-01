import { MenuItem, MenuSeparator } from "../components/Menu";
import { Tabs, TabsPanel } from "../components/Tabs";
import { t } from "../i18n";
import { focusIfLost, focusLater } from "../components/focusLater";
import { Notice } from "../components/Notice";
import { showMessage, showProblem } from "../components/Toasts";
import { createEffect, createMemo, createSignal, onSettled, Show } from "solid-js";
import type { ActionCardDto, AiSettingsDto, MeetingDto } from "@followgrid/protocol-ts";
import { FOLLOW_UP_ACTIONS, deleteMeeting, dispatchExpecting, errorMessage, getAiSettings, revealExport } from "../ipc";
import { displayTitle, meetingLength } from "../rules/format";
import { ActionBanner, ActionCards } from "../actions/ActionCards";
import { copySummary, showCopied } from "./copySummary";
import { createContent } from "./createContent";
import { createPlayer, type PlayStart } from "./createPlayer";
import { DeleteDialog } from "./DeleteDialog";
import { commandProblem } from "../rules/problems";
import { onMac } from "../rules/system";
import { ExportDialog } from "./ExportDialog";
import { LiveHead, type LiveCall } from "./LiveHead";
import { MeetingAudio } from "./MeetingAudio";
import { MeetingHead } from "./MeetingHead";
import { MeetingToolbar } from "./MeetingToolbar";
import { PlayerBar } from "./PlayerBar";
import { Summary } from "./Summary";
import { SummaryMenuItems } from "./SummaryMenuItems";
import { canSummarize } from "./summaryText";
import { Transcript } from "./Transcript";
import { activeLine } from "./transcriptView";
import { YourNotes } from "./YourNotes";
import type { SettingsTab } from "../settings/Settings";

export type MeetingTab = "notes" | "transcription" | "actions";

/** The tab of the section on screen. */
const SELECTED_TAB = ".toolbar [role=tab][aria-selected=true]";

interface MeetingDetailProps {
  meetingId: string;
  tab: MeetingTab;
  onTab: (tab: MeetingTab) => void;
  title: string;
  /** `null` when the meeting is not in the recent list (found only by search). */
  meeting: MeetingDto | null;
  /** The call while this meeting is being recorded. */
  live: LiveCall | null;
  cards: ActionCardDto[];
  start: PlayStart | null;
  onCard: (card: ActionCardDto) => void;
  onDeleted: (meetingId: string) => void;
  onOpenSettings: (tab?: SettingsTab) => void;
}

export function MeetingDetail(props: MeetingDetailProps) {
  const failCommand = (failure: unknown) => showProblem(commandProblem(errorMessage(failure)));
  const { summary, segments, notes, error, read, load, loadNotes } = createContent(() => props.meetingId);
  const player = createPlayer(props);
  /** The content, and the audio with it: a player that failed gets another try. */
  const loadAll = () => {
    player.retry();
    return load();
  };
  const [settings, setSettings] = createSignal<AiSettingsDto | null>(null);
  const active = createMemo(() => activeLine(segments(), player.playedMs()));
  const length = () => (props.meeting && meetingLength(props.meeting)) ?? 0;
  const status = () => props.meeting?.status ?? null;
  const waitingCards = () => props.cards.filter((card) => card.state === "pending_review").length;
  // While the call is recorded there is nothing to export, delete or play yet.
  const recording = () => props.live !== null || status() === "recording";
  /** What will come after the call, when the settings say anything will. */
  const afterCall = () => {
    const ai = settings();
    if (!ai || ai.speech_engine === "off") return null;
    return ai.summary_engine === "cloud" ? t().meeting.summaryAfterCall : t().meeting.transcriptAfterCall;
  };

  // The toolbar takes a hairline once the heading has passed under it, 64 px from the top of the pane.
  const [scrolled, setScrolled] = createSignal(false);
  let head!: HTMLElement;
  onSettled(() => {
    const observer = new IntersectionObserver(
      ([entry]) => setScrolled(entry!.boundingClientRect.top < entry!.rootBounds!.top),
      { rootMargin: "-64px 0px 0px", threshold: 1 },
    );
    observer.observe(head);
    return () => observer.disconnect();
  });

  // The provider and language named while the call is recorded, the summary written or after it failed.
  createEffect(
    () => recording() || status() === "preparing" || props.meeting?.summary_state === "failed",
    (needed) => {
      if (needed) void getAiSettings().then(setSettings, () => undefined);
    },
  );

  // Loads on open and again when the post-call work moves the meeting on: the transcript shows
  // as soon as it is published, while the summary is still being written.
  createEffect(
    () => `${status()}/${props.meeting?.transcript_state}/${props.meeting?.summary_state}`,
    () => void loadAll(),
  );

  // Stopping takes the pressed button away: a keyboard user goes on from the tabs that come back.
  let stoppedByKey = false;
  createEffect(
    () => props.live !== null,
    (live) => {
      if (!live && stoppedByKey) focusLater(SELECTED_TAB);
      stoppedByKey = false;
    },
  );
  const stop = (event: MouseEvent) => {
    stoppedByKey = event.detail === 0;
    return props.live?.stop();
  };

  const [exporting, setExporting] = createSignal(false);
  const [deleting, setDeleting] = createSignal(false);
  const [renaming, setRenaming] = createSignal(false);
  const remove = async () => {
    try {
      await deleteMeeting(props.meetingId);
      showMessage({ id: "deleted", tone: "success", title: t().meeting.deletedTitle, text: t().meeting.deletedText });
      props.onDeleted(props.meetingId);
    } catch (failure) {
      failCommand(failure);
    }
  };

  const saved = (name: string, folder: string, format: string) =>
    showMessage({
      id: "export",
      tone: "success",
      title: t().meeting.exportedTitle(format),
      text: folder ? `${folder} · ${name}` : name,
      action: {
        label: onMac() ? t().meeting.revealFinder : t().meeting.reveal,
        onAction: () => revealExport(name).catch(failCommand),
      },
    });

  // The button leaves with the failure: a keyboard user goes on from the tabs.
  const reload = async () => {
    await loadAll();
    focusIfLost(SELECTED_TAB);
  };

  /** The banner leaves with the Notes panel: focus goes on to the tab it opened. */
  const openActions = () => {
    props.onTab("actions");
    focusLater(SELECTED_TAB);
  };

  /** Puts the meeting back in the post-call work; the list refreshes on the daemon's event. */
  const again = async (type: "meeting_transcribe" | "meeting_summarize") => {
    try {
      await dispatchExpecting({ type, meeting_id: props.meetingId }, "meeting");
    } catch (failure) {
      failCommand(failure);
    }
  };

  /** The menus of the meeting and of its summary. */
  const onMenu = (value: string) => {
    const current = summary();
    if (value === "rename") setRenaming(true);
    else if (value === "delete") setDeleting(true);
    else if (value === "regenerate") void again("meeting_summarize");
    else if (value === "copy" && current) void copySummary(current);
  };

  return (
    <>
      <Tabs
        class="meeting-detail flex flex-col gap-4"
        value={props.live ? "notes" : props.tab}
        onValueChange={(value) => props.onTab(value as MeetingTab)}
      >
        <Show when={!props.live}>
          <MeetingToolbar
            scrolled={scrolled()}
            waitingCards={waitingCards()}
            actions={recording() ? undefined : { onExport: () => setExporting(true), onMenu }}
          >
            <MenuItem value="rename">{t().meeting.renameEntry}</MenuItem>
            <Show when={summary()}>
              <SummaryMenuItems ready={status() === "ready"} />
            </Show>
            <MenuSeparator />
            <MenuItem value="delete">{t().meeting.delete}</MenuItem>
          </MeetingToolbar>
        </Show>
        {/* One reading column, centred in the pane; the toolbar keeps the pane's width. */}
        <div class="mx-auto flex w-full max-w-190 flex-col gap-9 [@media(max-height:760px)]:gap-6">
          {/* One element for both heads: the toolbar watches it. */}
          <div ref={(element) => (head = element)}>
            <Show
              when={props.live}
              fallback={
                <MeetingHead
                  meetingId={props.meetingId}
                  title={props.title}
                  meeting={props.meeting}
                  segments={segments()}
                  durationMs={player.durationMs()}
                  renaming={renaming()}
                  onRenaming={setRenaming}
                  playing={player.playing()}
                  onPlay={player.playable() ? player.toggle : undefined}
                  onSeek={player.seek}
                  onFailure={failCommand}
                />
              }
            >
              {(live) => (
                <LiveHead
                  live={live()}
                  meeting={props.meeting}
                  renaming={renaming()}
                  onRenaming={setRenaming}
                  onStop={stop}
                  onFailure={failCommand}
                />
              )}
            </Show>
          </div>
          <Show when={error()}>
            {(message) => (
              <Notice role="alert" details={message()} onRetry={() => void reload()}>
                {t().failures.meeting}
              </Notice>
            )}
          </Show>
          <TabsPanel value="notes">
            {/* The parts above the notes come and go; the notes themselves never remount or move. */}
            <div class="flex min-w-0 flex-col gap-9 [@media(max-height:760px)]:gap-6">
              <ActionBanner cards={props.cards} onOpen={openActions} />
              <Show when={read().summary || props.meeting?.preparation}>
                <Summary
                  summary={summary()}
                  meeting={props.meeting}
                  settings={settings()}
                  onSeek={player.seek}
                  onOpenSettings={props.onOpenSettings}
                  onMenu={onMenu}
                  onSummarize={() => void again("meeting_summarize")}
                  onDelete={() => setDeleting(true)}
                  // Unknown until both are read: the button stays.
                  material={!read().segments || !read().notes || canSummarize(segments(), notes())}
                />
              </Show>
              <YourNotes
                meetingId={props.meetingId}
                live={recording()}
                read={read().notes}
                notes={notes()}
                playedMs={player.playedMs()}
                onSeek={player.seek}
                onChanged={() => void loadAll()}
                onNoteSaved={loadNotes}
              />
              <Show when={recording() && afterCall()}>{(text) => <p class="text-meta text-text-muted">{text()}</p>}</Show>
            </div>
          </TabsPanel>
          <TabsPanel value="transcription">
            <Show when={read().segments || props.meeting?.preparation}>
              <Transcript
                segments={segments()}
                notes={notes()}
                active={active()}
                playing={player.playing()}
                foundMs={props.start?.quiet && props.start.id === props.meetingId ? props.start.ms : null}
                meeting={props.meeting}
                onSeek={player.seek}
                onOpenSettings={props.onOpenSettings}
                onTranscribe={() => void again("meeting_transcribe")}
                onDelete={() => setDeleting(true)}
              />
            </Show>
          </TabsPanel>
          <Show when={FOLLOW_UP_ACTIONS}>
            <TabsPanel value="actions">
              <ActionCards cards={props.cards} onCard={props.onCard} />
            </TabsPanel>
          </Show>
        </div>
      </Tabs>
      {/* Outside the article, so it pins to the bottom of the whole pane. */}
      <Show when={!recording() && player.playable()}>
        <MeetingAudio meetingId={props.meetingId} player={player} />
      </Show>
      <ExportDialog
        open={exporting()}
        onClose={() => setExporting(false)}
        meetingId={props.meetingId}
        title={props.title}
        startedAtMs={props.meeting?.started_at_ms ?? Date.now()}
        durationMs={length()}
        transcriptWords={segments().reduce((sum, segment) => sum + segment.text.split(/\s+/).filter(Boolean).length, 0)}
        onCopied={showCopied}
        onSaved={saved}
      />
      <DeleteDialog
        open={deleting()}
        onClose={() => setDeleting(false)}
        onDelete={remove}
        title={props.meeting ? displayTitle(props.title, props.meeting.started_at_ms) : props.title}
        durationMs={length()}
        notes={notes().length}
        cards={props.cards}
      />
      <Show when={!recording()}>
        <PlayerBar
          playable={player.playable()}
          playing={player.playing()}
          playedMs={player.playedMs()}
          durationMs={player.durationMs()}
          onToggle={player.toggle}
          onBack={player.back}
          rate={player.rate()}
          onRate={player.changeSpeed}
          onSeek={player.seekQuietly}
        />
      </Show>
    </>
  );
}
