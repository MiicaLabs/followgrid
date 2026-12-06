import { t } from "../i18n";
import { Notice } from "../components/Notice";
import { createEditor, toMarkdown, type FollowgridEditor, type JSONContent } from "@followgrid/editor-core";
import { createSignal, onSettled, Show } from "solid-js";
import { dispatch, errorMessage, listNotes } from "../ipc";

const SAVE_DEBOUNCE_MS = 600;
/** The meeting's own note sits at the start of the recording; each save replaces it. */
const MEETING_NOTE_MS = 0;

interface NoteEditorProps {
  meetingId: string;
}

export function NoteEditor(props: NoteEditorProps) {
  const [error, setError] = createSignal<string | null>(null);
  let host: HTMLDivElement | undefined;

  onSettled(() => {
    if (!host) return;
    const element = host;
    let pending: JSONContent | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;
    let editor: FollowgridEditor | undefined;
    let closed = false;

    const save = async () => {
      const doc = pending;
      pending = null;
      if (doc === null) return;
      try {
        await dispatch({
          type: "note_upsert",
          meeting_id: props.meetingId,
          timestamp_ms: MEETING_NOTE_MS,
          tag: null,
          doc_json: JSON.stringify(doc),
          content_md: toMarkdown(doc),
        });
        setError(null);
      } catch (failure) {
        setError(errorMessage(failure));
      }
    };

    // The editor opens on the saved note, so notes written earlier are shown and edited in place.
    listNotes(props.meetingId)
      .then((notes) => {
        if (closed) return;
        const saved = notes.find((note) => note.timestamp_ms === MEETING_NOTE_MS);
        editor = createEditor({
          element,
          ...(saved ? { content: JSON.parse(saved.doc_json) as JSONContent } : {}),
          onUpdate: (doc) => {
            pending = doc;
            clearTimeout(timer);
            timer = setTimeout(() => void save(), SAVE_DEBOUNCE_MS);
          },
        });
      })
      .catch((failure) => setError(errorMessage(failure)));

    return () => {
      closed = true;
      clearTimeout(timer);
      void save();
      editor?.destroy();
    };
  });

  return (
    <section class="notes" aria-labelledby="notes-title">
      <h2 id="notes-title">{t().notes.label}</h2>
      <p class="hint">{t().notes.markers}</p>
      <div class="editor" ref={(element) => (host = element)} />
      <Show when={error()}>
        {(message) => (
          <Notice role="alert">
            {message()}
          </Notice>
        )}
      </Show>
    </section>
  );
}
