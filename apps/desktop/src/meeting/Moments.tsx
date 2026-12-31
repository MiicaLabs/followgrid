import { t } from "../i18n";
import { For, Show } from "solid-js";
import type { NoteDto } from "@followgrid/protocol-ts";
import { Citation } from "../components/Citation";

interface MomentsProps {
  notes: NoteDto[];
  onSeek: (ms: number) => void;
}

/** One line per note taken at a point of the call, as opposed to the meeting's own note at its start. */
export function Moments(props: MomentsProps) {
  const moments = () => props.notes.filter((note) => note.timestamp_ms !== 0 || note.tag !== null);
  /** "Décision : on garde le 14."; a marker without text is just its kind. */
  const line = (note: NoteDto) => {
    const text = note.content_md.trim();
    const kind = note.tag === null ? "" : (t().moments.kinds[note.tag] ?? note.tag);
    if (note.tag === null || note.tag === "marker") return text === "" ? kind : text;
    return text === "" ? kind : t().moments.labelled(kind, text);
  };
  return (
    <Show when={moments().length > 0}>
      <ul class="moments" aria-label={t().moments.title}>
        <For each={moments()}>
          {(note) => (
            <li>
              <Citation atMs={note.timestamp_ms} kind={note.tag ?? "note"} onSeek={props.onSeek} />
              <span>{line(note)}</span>
            </li>
          )}
        </For>
      </ul>
    </Show>
  );
}
