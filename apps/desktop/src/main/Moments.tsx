import { t } from "../i18n";
import { For, Show } from "solid-js";
import type { NoteDto } from "@followgrid/protocol-ts";
import { Citation } from "./Citation";

interface MomentsProps {
  notes: NoteDto[];
  onSeek: (ms: number) => void;
}

/** The notes taken at a point of the call, as opposed to the meeting's own note at its start. */
export function Moments(props: MomentsProps) {
  const moments = () => props.notes.filter((note) => note.timestamp_ms !== 0 || note.tag !== null);
  return (
    <Show when={moments().length > 0}>
      <section class="moments surface" aria-label={t().moments.title}>
        <h2>{t().moments.title}</h2>
        <ul>
          <For each={moments()}>
            {(note) => (
              <li>
                <Citation
                  atMs={note.timestamp_ms}
                  kind={note.tag ?? "note"}
                  onSeek={props.onSeek}
                />
                <Show when={note.tag !== null && note.tag !== "marker"}>
                  <span class="badge">/{note.tag}</span>
                </Show>
                <span>{note.tag === "marker" && note.content_md.trim() === "" ? t().moments.marker : note.content_md}</span>
              </li>
            )}
          </For>
        </ul>
      </section>
    </Show>
  );
}
