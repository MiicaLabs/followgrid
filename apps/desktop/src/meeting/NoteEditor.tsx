import { t } from "../i18n";
import { Notice } from "../components/Notice";
import { createEditor, toMarkdown, type FollowgridEditor, type JSONContent } from "@followgrid/editor-core";
import { createSignal, onSettled, Show } from "solid-js";
import { dispatch, errorMessage, listNotes } from "../ipc";

const SAVE_DEBOUNCE_MS = 600;
/** The meeting's own note sits at the start of the recording; each save replaces it. */
const MEETING_NOTE_MS = 0;

/** The placeholder, a CSS string on the host, shows while the document holds one empty paragraph. The inner space is
    for the focus line, taken back outside so the text stays on the column's edge. */
const EDITOR =
  "editor -mx-2 min-h-12 rounded-tile px-2 py-1 focus-within:outline-2 focus-within:-outline-offset-2 " +
  "focus-within:outline-text-primary [&_.ProseMirror]:min-h-10 [&_.ProseMirror]:outline-none " +
  "[&_.ProseMirror>p:only-child:has(>br:only-child)]:before:pointer-events-none " +
  "[&_.ProseMirror>p:only-child:has(>br:only-child)]:before:text-text-muted " +
  "[&_.ProseMirror>p:only-child:has(>br:only-child)]:before:content-(--placeholder)";

interface NoteEditorProps {
  meetingId: string;
  onSaved?: () => void;
}

export function NoteEditor(props: NoteEditorProps) {
  const [error, setError] = createSignal<{ what: "noteRead" | "noteSave"; details: string } | null>(null);
  let retry: (() => void) | undefined;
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
        props.onSaved?.();
      } catch (failure) {
        // Kept, so that trying again or leaving the meeting saves it.
        pending ??= doc;
        setError({ what: "noteSave", details: errorMessage(failure) });
      }
    };
    retry = () => void save();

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
        // The editor's element says what it is to assistive technology.
        const field = element.querySelector(".ProseMirror");
        field?.setAttribute("role", "textbox");
        field?.setAttribute("aria-multiline", "true");
        field?.setAttribute("aria-label", t().notes.label);
      })
      .catch((failure) => setError({ what: "noteRead", details: errorMessage(failure) }));

    return () => {
      closed = true;
      clearTimeout(timer);
      void save();
      editor?.destroy();
    };
  });

  return (
    <>
      <div class={EDITOR} style={{ "--placeholder": JSON.stringify(t().notes.placeholder) }} ref={(element) => (host = element)} />
      <Show when={error()}>
        {(failure) => (
          <Notice
            role="alert"
            details={failure().details}
            onRetry={failure().what === "noteSave" ? () => retry?.() : undefined}
          >
            {t().failures[failure().what]}
          </Notice>
        )}
      </Show>
    </>
  );
}
