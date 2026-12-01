import { Button } from "@ui-sdk/solid/button";
import { confirm } from "@ui-sdk/solid/alert-dialog";
import { createEffect, createMemo, createSignal, onCleanup, onSettled, Show } from "solid-js";
import type { ActionCardDto, MeetingSummaryDto, NoteDto, SegmentDto } from "@followgrid/protocol-ts";
import {
  audioUrl,
  deleteMeeting,
  errorMessage,
  exportMarkdown,
  exportToFolder,
  getMeetingSummary,
  listNotes,
  listSegments,
} from "../ipc";
import { ActionCards } from "./ActionCards";
import { Moments } from "./Moments";
import { NoteEditor } from "./NoteEditor";
import { Summary } from "./Summary";
import { Transcript } from "./Transcript";

/** Where a play link asks the player to begin, for one meeting. */
export interface PlayStart {
  id: string;
  ms: number;
}

interface MeetingDetailProps {
  meetingId: string;
  title: string;
  cards: ActionCardDto[];
  start: PlayStart | null;
  onCard: (card: ActionCardDto) => void;
  onDeleted: (meetingId: string) => void;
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
  const [playable, setPlayable] = createSignal(true);
  const active = createMemo(() => activeLine(segments(), playedMs()));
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

  onSettled(() => {
    void load();
  });

  const seek = (ms: number) => {
    if (!player) return;
    player.currentTime = ms / 1000;
    void player.play().catch(() => undefined);
  };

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
    if (waiting === null) return;
    const ms = waiting;
    waiting = null;
    seek(ms);
  };

  const [done, setDone] = createSignal<"copied" | "saved" | null>(null);
  let doneTimer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(doneTimer));

  const confirmed = (what: "copied" | "saved") => {
    setError(null);
    setDone(what);
    clearTimeout(doneTimer);
    doneTimer = setTimeout(() => setDone(null), 2000);
  };

  const copyMarkdown = async () => {
    try {
      await navigator.clipboard.writeText(await exportMarkdown(props.meetingId));
      confirmed("copied");
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  /** The shell asks for the folder; nothing is saved, and nothing is shown, when it is cancelled. */
  const saveMarkdown = async () => {
    try {
      if ((await exportToFolder(props.meetingId)) !== null) confirmed("saved");
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const remove = async () => {
    const yes = await confirm({
      title: "Delete this meeting?",
      description: "Its transcript, notes, actions and audio are erased from this device. This cannot be undone.",
      confirmLabel: "Delete",
    });
    if (!yes) return;
    try {
      await deleteMeeting(props.meetingId);
      props.onDeleted(props.meetingId);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  return (
    <article class="meeting-detail">
      <header class="meeting-head">
        <h1>{props.title}</h1>
        <span class="head-actions">
          <Button onClick={() => void load()}>Reload</Button>
          <Button onClick={() => void copyMarkdown()}>{done() === "copied" ? "Copied" : "Copy as Markdown"}</Button>
          <Button onClick={() => void saveMarkdown()}>{done() === "saved" ? "Saved" : "Export to folder"}</Button>
          <Button data-variant="destructive" onClick={remove}>
            Delete meeting
          </Button>
        </span>
      </header>
      <Show when={error()}>
        {(message) => (
          <p class="notice" role="alert">
            {message()}
          </p>
        )}
      </Show>
      <div class="meeting-columns">
        <div class="column">
          <Summary summary={summary()} onSeek={seek} />
          <Moments notes={notes()} onSeek={seek} />
          <NoteEditor meetingId={props.meetingId} />
          <ActionCards cards={props.cards} onCard={props.onCard} />
        </div>
        <div class="column">
          <section class="player" aria-label="Audio">
            <Show when={playable()} fallback={<p class="empty">No audio to play for this meeting</p>}>
              <audio
                ref={(element) => (player = element)}
                controls
                preload="metadata"
                src={audioUrl(props.meetingId)}
                onTimeUpdate={(event) => setPlayedMs(event.currentTarget.currentTime * 1000)}
                onLoadedMetadata={onMetadata}
                onError={() => setPlayable(false)}
              />
            </Show>
          </section>
          <Transcript segments={segments()} active={active()} onSeek={seek} />
        </div>
      </div>
    </article>
  );
}
