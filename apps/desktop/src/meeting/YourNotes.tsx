import { Button } from "../components/Button";
import { t } from "../i18n";
import { createSignal, For, Show } from "solid-js";
import type { NoteDto } from "@followgrid/protocol-ts";
import { Notice } from "../components/Notice";
import { dispatch, errorMessage } from "../ipc";
import { ITEM } from "./item";
import { Moments } from "./Moments";
import { NoteEditor } from "./NoteEditor";

const KINDS = ["decision", "action", "question"] as const;
const EMPTY_DOC = JSON.stringify({ type: "doc", content: [{ type: "paragraph" }] });

interface YourNotesProps {
  meetingId: string;
  /** The meeting is being recorded: a marker takes the live position, not the player's. */
  live: boolean;
  notes: NoteDto[];
  /** The notes were read: before that, an editor would open empty and save over the stored one. */
  read: boolean;
  playedMs: number;
  onSeek: (ms: number) => void;
  /** A marker was added: the notes are loaded again. */
  onChanged: () => void;
  /** The written note was saved. */
  onNoteSaved?: () => void;
}

/** The user's own notes: markers for a moment of the call, the lines taken at one, and the note editor. */
export function YourNotes(props: YourNotesProps) {
  const [error, setError] = createSignal<string | null>(null);

  const mark = async (tag: (typeof KINDS)[number]) => {
    try {
      await dispatch({
        type: "note_upsert",
        meeting_id: props.meetingId,
        timestamp_ms: props.live ? null : Math.round(props.playedMs),
        tag,
        doc_json: EMPTY_DOC,
        content_md: "",
      });
      setError(null);
      props.onChanged();
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  return (
    <section class="rounded-card-lg border border-border-strong px-7 py-6.5" aria-labelledby="notes-title">
      <div class="flex flex-wrap items-center justify-between gap-x-4 pb-3">
        <h2 id="notes-title" class="text-heading">{t().notes.label}</h2>
        <span class="text-meta text-text-muted">{t().notes.never}</span>
      </div>
      <Moments notes={props.notes} onSeek={props.onSeek} />
      <div class={ITEM}>
        <div class="min-w-0 flex-[1_1_20rem]">
          <Show when={props.read}>
            <NoteEditor meetingId={props.meetingId} onSaved={props.onNoteSaved} />
          </Show>
        </div>
        <div class="flex flex-wrap gap-2" role="group" aria-label={t().notes.mark}>
          <For each={KINDS}>
            {(kind) => (
              <Button size="sm" onClick={() => void mark(kind)}>
                {t().moments.kinds[kind]}
              </Button>
            )}
          </For>
        </div>
      </div>
      <Show when={error()}>
        {(message) => (
          <Notice role="alert" details={message()}>
            {t().failures.mark}
          </Notice>
        )}
      </Show>
    </section>
  );
}
