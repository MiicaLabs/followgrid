import { createEditor, toMarkdown, type JSONContent } from "@followgrid/editor-core";
import { createSignal, onSettled, Show } from "solid-js";
import { dispatch, errorMessage } from "../ipc";

const SAVE_DEBOUNCE_MS = 600;

interface NoteEditorProps {
  meetingId: string;
}

export function NoteEditor(props: NoteEditorProps) {
  const [error, setError] = createSignal<string | null>(null);
  let host: HTMLDivElement | undefined;

  onSettled(() => {
    if (!host) return;
    let pending: JSONContent | null = null;
    let timer: ReturnType<typeof setTimeout> | undefined;

    const save = async () => {
      const doc = pending;
      pending = null;
      if (doc === null) return;
      try {
        await dispatch({
          type: "note_upsert",
          meeting_id: props.meetingId,
          timestamp_ms: Date.now(),
          doc_json: JSON.stringify(doc),
          content_md: toMarkdown(doc),
        });
        setError(null);
      } catch (failure) {
        setError(errorMessage(failure));
      }
    };

    const editor = createEditor({
      element: host,
      onUpdate: (doc) => {
        pending = doc;
        clearTimeout(timer);
        timer = setTimeout(() => void save(), SAVE_DEBOUNCE_MS);
      },
    });

    return () => {
      clearTimeout(timer);
      void save();
      editor.destroy();
    };
  });

  return (
    <section class="notes" aria-label="Notes">
      <div class="editor" ref={(element) => (host = element)} />
      <Show when={error()}>
        {(message) => (
          <p class="notice" role="alert">
            {message()}
          </p>
        )}
      </Show>
    </section>
  );
}
