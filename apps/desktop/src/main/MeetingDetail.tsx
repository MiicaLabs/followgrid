import { t } from "../i18n";
import { Icon } from "../components/Icon";
import { Notice } from "../components/Notice";
import { Input } from "@ui-sdk/solid/input";
import { Button } from "@ui-sdk/solid/button";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "@ui-sdk/solid/menu";
import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/solid/tabs";
import { toast } from "@ui-sdk/solid/toast";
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
import { meetingMeta } from "../format";
import { ActionBanner, ActionCards } from "./ActionCards";
import { DeleteDialog } from "./DeleteDialog";
import { ExportDialog } from "./ExportDialog";
import { PlayerBar } from "./PlayerBar";
import { nextSpeed, rate, rewound, setRate, spaceTogglesPlay } from "./playerView";
import { Summary } from "./Summary";
import { Transcript } from "./Transcript";
import { parseEngine } from "./transcriptView";
import { YourNotes } from "./YourNotes";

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
  cards: ActionCardDto[];
  start: PlayStart | null;
  onCard: (card: ActionCardDto) => void;
  onDeleted: (meetingId: string) => void;
  onOpenSettings: () => void;
}

/** The line being played: the last one that started, while it has not ended. */
function activeLine(segments: SegmentDto[], ms: number): number {
  let found = -1;
  for (let i = 0; i < segments.length; i++) {
    const segment = segments[i];
    if (segment && segment.start_ms <= ms) found = i;
    else break;
  }
  const segment = segments[found];
  return segment && ms <= segment.end_ms ? found : -1;
}

export function MeetingDetail(props: MeetingDetailProps) {
  const [error, setError] = createSignal<string | null>(null);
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
    const failed = [summaryResult, segmentsResult, notesResult].find((r) => r.status === "rejected");
    setError(failed?.status === "rejected" ? errorMessage(failed.reason) : null);
  };

  // The provider and language named while the summary is written or after it failed.
  createEffect(
    () => status() === "preparing" || props.meeting?.summary_state === "failed",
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
  const [done, setDone] = createSignal<"copied" | null>(null);
  let doneTimer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(doneTimer));

  const confirmed = (what: "copied") => {
    setError(null);
    setDone(what);
    clearTimeout(doneTimer);
    doneTimer = setTimeout(() => setDone(null), 2000);
  };

  const remove = async () => {
    try {
      await deleteMeeting(props.meetingId);
      toast({ id: "deleted", title: t().meeting.deletedTitle, description: t().meeting.deletedText });
      props.onDeleted(props.meetingId);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const saved = (name: string, folder: string, format: string) =>
    toast({
      id: "export",
      title: t().meeting.exportedTitle(format),
      description: folder ? `${folder} · ${name}` : name,
      action: {
        label: t().meeting.reveal,
        onAction: () => revealExport(name).catch((failure) => setError(errorMessage(failure))),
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
      setError(errorMessage(failure));
    }
  };

  /** Puts the meeting back in the post-call work; the list refreshes on the daemon's event. */
  const again = async (type: "meeting_transcribe" | "meeting_summarize") => {
    setError(null);
    try {
      await dispatchExpecting({ type, meeting_id: props.meetingId }, "meeting");
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  return (
    <>
      <Tabs class="meeting-detail" value={props.tab} onValueChange={(value) => props.onTab(value as MeetingTab)}>
        <div class="toolbar">
          <TabsList aria-label={t().meeting.sections}>
            <TabsTab value="notes">{t().meeting.notes}</TabsTab>
            <TabsTab value="transcription">{t().meeting.transcription}</TabsTab>
            <TabsTab value="actions">{t().meeting.actionsTab(waitingCards())}</TabsTab>
          </TabsList>
          <span class="toolbar-actions">
            <span class="hint" role="status">
              {done() === "copied" ? t().meeting.copied : ""}
            </span>
            <span class="toolbar-group">
              <Button data-size="sm" onClick={() => setExporting(true)}>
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
          </span>
        </div>
        <header class="meeting-head">
          <div class="meeting-title">
            <Show when={props.meeting}>{(meeting) => <p class="meeting-meta">{meetingMeta(meeting())}</p>}</Show>
            <div class="title-row">
              <Show
                when={renaming()}
                fallback={
                  <>
                    <h1>{props.title}</h1>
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
                      if (event.key === "Enter") event.currentTarget.blur();
                      if (event.key === "Escape") {
                        setDraft(props.title);
                        event.currentTarget.blur();
                      }
                    }}
                  />
                </h1>
              </Show>
            </div>
            <p class="meeting-legend">
              <Show when={props.meeting && !props.meeting.voices_mixed}>
                <span data-source="mic">{t().transcript.you}</span>
                <span data-source="system">{t().transcript.others}</span>
              </Show>
              <span class="badge">
                <Icon name="lock" size={12} />
                {t().meeting.capturedLocally}
              </span>
              <Show when={cloud()}>
                {(host) => (
                  <span class="badge">
                    <Icon name="share" size={12} />
                    {t().meeting.transcribedBy(host())}
                  </span>
                )}
              </Show>
            </p>
          </div>
        </header>
        <Show when={error()}>
          {(message) => (
            <Notice role="alert">
              {message()}
            </Notice>
          )}
        </Show>
          <TabsPanel value="notes">
            <ActionBanner cards={props.cards} onOpen={() => props.onTab("actions")} />
            <div class="notes-layout">
              <div class="column">
                <Summary
                  summary={summary()}
                  meeting={props.meeting}
                  settings={settings()}
                  onSeek={seek}
                  onOpenSettings={props.onOpenSettings}
                  onSummarize={() => void again("meeting_summarize")}
                />
                <YourNotes
                  meetingId={props.meetingId}
                  live={status() === "recording"}
                  notes={notes()}
                  playedMs={playedMs()}
                  onSeek={seek}
                  onChanged={() => void load()}
                />
              </div>
              <ActionCards cards={props.cards} preparing={status() === "preparing"} onCard={props.onCard} />
            </div>
          </TabsPanel>
          <TabsPanel value="transcription">
            <Transcript
              segments={segments()}
              notes={notes()}
              active={active()}
              playing={playing()}
              playedMs={playedMs()}
              durationMs={durationMs()}
              meeting={props.meeting}
              onSeek={seek}
              onOpenSettings={props.onOpenSettings}
              onTranscribe={() => void again("meeting_transcribe")}
            />
          </TabsPanel>
          <TabsPanel value="actions">
            <ActionCards cards={props.cards} preparing={status() === "preparing"} onCard={props.onCard} />
          </TabsPanel>
      </Tabs>
      {/* Outside the article, so it pins to the bottom of the whole pane. */}
      <Show when={playable()}>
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
        onCopied={() => confirmed("copied")}
        onSaved={saved}
      />
      <DeleteDialog
        open={deleting()}
        onClose={() => setDeleting(false)}
        onDelete={remove}
        title={props.title}
        durationMs={props.meeting?.ended_at_ms ? props.meeting.ended_at_ms - props.meeting.started_at_ms : 0}
        notes={notes().length}
        cards={props.cards}
      />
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
    </>
  );
}
