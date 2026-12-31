import { t } from "../i18n";
import { Icon } from "../components/Icon";
import { Notice } from "../components/Notice";
import { showMessage, showProblem } from "../components/Toasts";
import { Input } from "@ui-sdk/solid/input";
import { Button } from "@ui-sdk/solid/button";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "@ui-sdk/solid/menu";
import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/solid/tabs";
import { createEffect, createMemo, createSignal, onCleanup, onSettled, Show } from "solid-js";
import type {
  ActionCardDto,
  AiSettingsDto,
  MeetingDto,
  MeetingSummaryDto,
  NoteDto,
  SegmentDto,
} from "@followgrid/protocol-ts";
import {
  FOLLOW_UP_ACTIONS,
  audioUrl,
  deleteMeeting,
  dispatchExpecting,
  errorMessage,
  getAiSettings,
  getMeetingSummary,
  listNotes,
  listSegments,
  renameMeeting,
  revealExport,
} from "../ipc";
import { displayTitle, meetingMeta } from "../rules/format";
import { ActionBanner, ActionCards } from "../actions/ActionCards";
import { DeleteDialog } from "./DeleteDialog";
import { commandProblem } from "../rules/problems";
import { onMac } from "../rules/system";
import { ExportDialog } from "./ExportDialog";
import { PlayerBar } from "./PlayerBar";
import { nextSpeed, rate, rewound, setRate, spaceTogglesPlay } from "./playerView";
import { SpeechLanes } from "./SpeechLanes";
import { Summary } from "./Summary";
import { canSummarize } from "./summaryText";
import { Transcript } from "./Transcript";
import { activeLine, parseEngine } from "./transcriptView";
import { YourNotes } from "./YourNotes";
import type { SettingsTab } from "../settings/Settings";

/** Where a play link asks the player to begin, for one meeting. */
export interface PlayStart {
  id: string;
  ms: number;
}

export type MeetingTab = "notes" | "transcription" | "actions";

interface MeetingDetailProps {
  meetingId: string;
  tab: MeetingTab;
  onTab: (tab: MeetingTab) => void;
  title: string;
  /** `null` when the meeting is not in the recent list (found only by search). */
  meeting: MeetingDto | null;
  /** The call being recorded is paused. */
  paused: boolean;
  cards: ActionCardDto[];
  start: PlayStart | null;
  onCard: (card: ActionCardDto) => void;
  onDeleted: (meetingId: string) => void;
  onOpenSettings: (tab?: SettingsTab) => void;
}

export function MeetingDetail(props: MeetingDetailProps) {
  const [error, setError] = createSignal<string | null>(null);
  // Which parts were read at least once: nothing is called missing before that.
  const [read, setRead] = createSignal({ summary: false, segments: false, notes: false });
  const failCommand = (failure: unknown) => showProblem(commandProblem(errorMessage(failure)));
  const [summary, setSummary] = createSignal<MeetingSummaryDto | null>(null);
  const [segments, setSegments] = createSignal<SegmentDto[]>([]);
  const [notes, setNotes] = createSignal<NoteDto[]>([]);
  const [playedMs, setPlayedMs] = createSignal(0);
  const [durationMs, setDurationMs] = createSignal(0);
  const [playing, setPlaying] = createSignal(false);
  const [playable, setPlayable] = createSignal(true);
  const [settings, setSettings] = createSignal<AiSettingsDto | null>(null);
  const active = createMemo(() => activeLine(segments(), playedMs()));
  const status = () => props.meeting?.status ?? null;
  /** The endpoint that made the transcript, when it was not this computer. */
  const cloud = () => {
    const engine = parseEngine(props.meeting?.transcript_engine ?? null);
    return engine?.kind === "cloud" ? engine.host : null;
  };
  const waitingCards = () => props.cards.filter((card) => card.state === "pending_review").length;
  // While the call is recorded there is nothing to export, delete or play yet.
  const recording = () => status() === "recording";
  /** What will come after the call, when the settings say anything will. */
  const afterCall = () => {
    const ai = settings();
    if (!ai || ai.speech_engine === "off") return null;
    return ai.summary_engine === "cloud" ? t().meeting.summaryAfterCall : t().meeting.transcriptAfterCall;
  };
  let player: HTMLAudioElement | undefined;

  /** Each part loads on its own, so a failure in one leaves the others on screen. */
  const load = async () => {
    setPlayable(true);
    const [summaryResult, segmentsResult, notesResult] = await Promise.allSettled([
      getMeetingSummary(props.meetingId),
      listSegments(props.meetingId),
      listNotes(props.meetingId),
    ]);
    if (summaryResult.status === "fulfilled") setSummary(summaryResult.value);
    if (segmentsResult.status === "fulfilled") setSegments(segmentsResult.value);
    if (notesResult.status === "fulfilled") setNotes(notesResult.value);
    setRead((before) => ({
      summary: before.summary || summaryResult.status === "fulfilled",
      segments: before.segments || segmentsResult.status === "fulfilled",
      notes: before.notes || notesResult.status === "fulfilled",
    }));
    const failed = [summaryResult, segmentsResult, notesResult].find((r) => r.status === "rejected");
    setError(failed?.status === "rejected" ? errorMessage(failed.reason) : null);
  };

  // The toolbar takes a hairline once the heading has passed under it, 56 px from the top of the pane.
  const [scrolled, setScrolled] = createSignal(false);
  let head!: HTMLElement;
  onSettled(() => {
    const observer = new IntersectionObserver(
      ([entry]) => setScrolled(entry!.boundingClientRect.top < entry!.rootBounds!.top),
      { rootMargin: "-56px 0px 0px", threshold: 1 },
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
    () => void load(),
  );

  const seek = (ms: number) => {
    if (!player) return;
    player.currentTime = ms / 1000;
    void player.play().catch(() => undefined);
  };

  const toggle = () => {
    if (!player) return;
    if (player.paused) void player.play().catch(() => undefined);
    else player.pause();
  };

  const seekQuietly = (ms: number) => {
    if (player) player.currentTime = ms / 1000;
  };

  const back = () => seekQuietly(rewound(playedMs()));

  // The speed is kept for the session: each new audio element takes it on load.
  createEffect(rate, (value) => {
    if (player) player.playbackRate = value;
  });

  // Space plays or pauses unless the focused element has a use for it.
  onSettled(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.code !== "Space" || event.repeat || event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey) return;
      const element = event.target instanceof HTMLElement ? event.target : document.body;
      if (!spaceTogglesPlay({ tag: element.tagName, editable: element.isContentEditable, role: element.getAttribute("role") })) return;
      event.preventDefault();
      toggle();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  // A link's start waits for the audio metadata: a position cannot be set before it is known.
  let waiting: number | null = null;
  createEffect(
    () => props.start,
    (start) => {
      if (start === null || start.id !== props.meetingId) return;
      if (player && player.readyState >= HTMLMediaElement.HAVE_METADATA) seek(start.ms);
      else waiting = start.ms;
    },
  );
  const onMetadata = () => {
    if (player) player.playbackRate = rate();
    if (waiting === null) return;
    const ms = waiting;
    waiting = null;
    seek(ms);
  };

  const [exporting, setExporting] = createSignal(false);
  const [deleting, setDeleting] = createSignal(false);
  const remove = async () => {
    try {
      await deleteMeeting(props.meetingId);
      showMessage({ id: "deleted", tone: "success", title: t().meeting.deletedTitle, text: t().meeting.deletedText });
      props.onDeleted(props.meetingId);
    } catch (failure) {
      failCommand(failure);
    }
  };

  const copied = () =>
    showMessage({ id: "copied", tone: "success", title: t().meeting.copiedTitle, text: t().meeting.copiedText });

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

  // The title is edited in place; the list refreshes once the daemon announces the change.
  const [draft, setDraft] = createSignal(props.title);
  const [renaming, setRenaming] = createSignal(false);
  createEffect(
    () => props.title,
    (title) => {
      setDraft(title);
    },
  );
  const rename = async () => {
    setRenaming(false);
    const title = draft().trim();
    if (title === "" || title === props.title) {
      setDraft(props.title);
      return;
    }
    try {
      await renameMeeting(props.meetingId, title);
    } catch (failure) {
      setDraft(props.title);
      failCommand(failure);
    }
  };

  // The button leaves with the failure: a keyboard user goes on from the tabs.
  const reload = async () => {
    await load();
    setTimeout(() => {
      if (document.activeElement !== document.body) return;
      document.querySelector<HTMLElement>(".toolbar [role=tab][aria-selected=true]")?.focus();
    });
  };

  /** The banner leaves with the Notes panel: focus goes on to the tab it opened. */
  const openActions = () => {
    props.onTab("actions");
    setTimeout(() => document.querySelector<HTMLElement>(".toolbar [role=tab][aria-selected=true]")?.focus());
  };

  /** Puts the meeting back in the post-call work; the list refreshes on the daemon's event. */
  const again = async (type: "meeting_transcribe" | "meeting_summarize") => {
    try {
      await dispatchExpecting({ type, meeting_id: props.meetingId }, "meeting");
    } catch (failure) {
      failCommand(failure);
    }
  };

  return (
    <>
      <Tabs class="meeting-detail" value={props.tab} onValueChange={(value) => props.onTab(value as MeetingTab)}>
        <div class="toolbar" data-scrolled={scrolled() ? "" : undefined}>
          <TabsList aria-label={t().meeting.sections}>
            <TabsTab value="notes">{t().meeting.notes}</TabsTab>
            <TabsTab value="transcription">{t().meeting.transcription}</TabsTab>
            <Show when={FOLLOW_UP_ACTIONS}>
              <TabsTab value="actions">{t().meeting.actionsTab(waitingCards())}</TabsTab>
            </Show>
          </TabsList>
          <Show when={!recording()}>
            <span class="toolbar-actions">
              <Button onClick={() => setExporting(true)}>
                <Icon name="share" />
                {t().meeting.exporter}
              </Button>
              <Menu onAction={(value) => value === "delete" && setDeleting(true)}>
                <MenuTrigger class="icon-button" aria-label={t().meeting.actions}>
                  <Icon name="ellipsis" />
                </MenuTrigger>
                <MenuContent>
                  <MenuItem value="delete">{t().meeting.delete}</MenuItem>
                </MenuContent>
              </Menu>
            </span>
          </Show>
        </div>
        <header class="meeting-head" ref={(element) => (head = element)}>
          <div class="meeting-kicker">
            <p class="meeting-meta">{props.meeting ? meetingMeta(props.meeting, props.paused) : ""}</p>
            <span class="meeting-source">
              <span>
                <Icon name="lock" size={14} />
                {t().meeting.capturedLocally}
              </span>
              <Show when={cloud()}>{(host) => <span>{t().meeting.transcribedBy(host())}</span>}</Show>
            </span>
          </div>
          <div class="title-row">
            <Show
              when={renaming()}
              fallback={
                <>
                  {/* The line above gives the date; without it the stored title is shown. */}
                  <h1>{props.meeting ? displayTitle(props.title) : props.title}</h1>
                  <button
                    type="button"
                    class="icon-button"
                    aria-label={t().meeting.rename}
                    onClick={() => setRenaming(true)}
                  >
                    <Icon name="pencil" />
                  </button>
                </>
              }
            >
              <h1>
                <Input
                  class="title-input"
                  type="text"
                  aria-label={t().meeting.titleLabel}
                  value={draft()}
                  maxlength={200}
                  ref={(field) => setTimeout(() => (field.focus(), field.select()))}
                  onValueChange={setDraft}
                  onBlur={() => void rename()}
                  onKeyDown={(event) => {
                    if (event.key !== "Enter" && event.key !== "Escape") return;
                    if (event.key === "Escape") setDraft(props.title);
                    const row = event.currentTarget.closest(".title-row");
                    event.currentTarget.blur();
                    // Back to the button that opened the field.
                    setTimeout(() => row?.querySelector<HTMLElement>(".icon-button")?.focus());
                  }}
                />
              </h1>
            </Show>
          </div>
          <Show when={!props.meeting?.voices_mixed && segments().length > 0}>
            <SpeechLanes segments={segments()} durationMs={durationMs()} onSeek={seek} />
          </Show>
        </header>
        <Show when={error()}>
          {(message) => (
            <Notice role="alert" details={message()} onRetry={() => void reload()}>
              {t().failures.meeting}
            </Notice>
          )}
        </Show>
          <TabsPanel value="notes">
            {/* The parts above the notes come and go; the notes themselves never remount or move. */}
            <div class="column">
              <ActionBanner cards={props.cards} onOpen={openActions} />
              <Show when={read().summary || props.meeting?.preparation}>
                <Summary
                  summary={summary()}
                  meeting={props.meeting}
                  settings={settings()}
                  onSeek={seek}
                  onOpenSettings={props.onOpenSettings}
                  onSummarize={() => void again("meeting_summarize")}
                  // Unknown until both are read: the button stays.
                  material={!read().segments || !read().notes || canSummarize(segments(), notes())}
                />
              </Show>
              <YourNotes
                meetingId={props.meetingId}
                live={recording()}
                read={read().notes}
                notes={notes()}
                playedMs={playedMs()}
                onSeek={seek}
                onChanged={() => void load()}
                // The notes only: a summary can be offered as soon as something is written.
                onNoteSaved={() => void listNotes(props.meetingId).then(setNotes, () => undefined)}
              />
              <Show when={recording() && afterCall()}>{(text) => <p class="hint">{text()}</p>}</Show>
            </div>
          </TabsPanel>
          <TabsPanel value="transcription">
            <Show when={read().segments || props.meeting?.preparation}>
              <Transcript
                segments={segments()}
                notes={notes()}
                active={active()}
                playing={playing()}
                meeting={props.meeting}
                onSeek={seek}
                onOpenSettings={props.onOpenSettings}
                onTranscribe={() => void again("meeting_transcribe")}
              />
            </Show>
          </TabsPanel>
          <Show when={FOLLOW_UP_ACTIONS}>
            <TabsPanel value="actions">
              <ActionCards cards={props.cards} onCard={props.onCard} />
            </TabsPanel>
          </Show>
      </Tabs>
      {/* Outside the article, so it pins to the bottom of the whole pane. */}
      <Show when={!recording() && playable()}>
        <audio
          hidden
          ref={(element) => (player = element)}
          preload="metadata"
          src={audioUrl(props.meetingId)}
          onTimeUpdate={(event) => setPlayedMs(event.currentTarget.currentTime * 1000)}
          onLoadedMetadata={onMetadata}
          onDurationChange={(event) => {
            const seconds = event.currentTarget.duration;
            setDurationMs(Number.isFinite(seconds) ? seconds * 1000 : 0);
          }}
          onPlay={() => setPlaying(true)}
          onPause={() => setPlaying(false)}
          onEnded={() => setPlaying(false)}
          onError={() => setPlayable(false)}
        />
      </Show>
      <ExportDialog
        open={exporting()}
        onClose={() => setExporting(false)}
        meetingId={props.meetingId}
        title={props.title}
        startedAtMs={props.meeting?.started_at_ms ?? Date.now()}
        durationMs={props.meeting?.ended_at_ms ? props.meeting.ended_at_ms - props.meeting.started_at_ms : 0}
        transcriptWords={segments().reduce((sum, segment) => sum + segment.text.split(/\s+/).filter(Boolean).length, 0)}
        onCopied={copied}
        onSaved={saved}
      />
      <DeleteDialog
        open={deleting()}
        onClose={() => setDeleting(false)}
        onDelete={remove}
        title={props.meeting ? displayTitle(props.title, props.meeting.started_at_ms) : props.title}
        durationMs={props.meeting?.ended_at_ms ? props.meeting.ended_at_ms - props.meeting.started_at_ms : 0}
        notes={notes().length}
        cards={props.cards}
      />
      <Show when={!recording()}>
        <PlayerBar
          playable={playable()}
          playing={playing()}
          playedMs={playedMs()}
          durationMs={durationMs()}
          onToggle={toggle}
          onBack={back}
          rate={rate()}
          onRate={() => setRate(nextSpeed(rate()))}
          onSeek={seekQuietly}
        />
      </Show>
    </>
  );
}
