import { t } from "../i18n";
import { For, Show } from "solid-js";
import type { NoteDto } from "@followgrid/protocol-ts";
import { Citation } from "./Citation";

interface MomentsProps {
  notes: NoteDto[];
  onSeek: (ms: number) => void;
}

/** One line per note taken at a point of the call, as opposed to the meeting's own note at its start. */
export function Moments(props: MomentsProps) {
  const moments = () => props.notes.filter((note) => note.timestamp_ms !== 0 || note.tag !== null);
  return (
    <Show when={moments().length > 0}>
      <ul class="moments" aria-label={t().moments.title}>
        <For each={moments()}>
          {(note) => (
            <li>
              <Citation atMs={note.timestamp_ms} kind={note.tag ?? "note"} onSeek={props.onSeek} />
              <span>{note.content_md.trim() === "" && note.tag !== null ? (t().moments.kinds[note.tag] ?? note.tag) : note.content_md}</span>
              <Show when={note.tag !== null && note.tag !== "marker" && note.content_md.trim() !== ""}>
                <span class="badge">/{note.tag}</span>
              </Show>
            </li>
          )}
        </For>
      </ul>
    </Show>
  );
}
