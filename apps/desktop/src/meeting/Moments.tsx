import { t } from "../i18n";
import { For, Show } from "solid-js";
import type { NoteDto } from "@followgrid/protocol-ts";
import { Citation } from "../components/Citation";
import { ITEM, ITEM_TEXT } from "./item";
import { moments } from "./transcriptView";

interface MomentsProps {
  notes: NoteDto[];
  onSeek: (ms: number) => void;
}

/** One line per note taken at a point of the call: "Décision. On garde le 14."; a marker without text is just its kind. */
export function Moments(props: MomentsProps) {
  const kind = (note: NoteDto) => {
    if (note.tag === null || (note.tag === "marker" && note.content_md.trim() !== "")) return "";
    return t().moments.kinds[note.tag] ?? note.tag;
  };
  return (
    <Show when={moments(props.notes).length > 0}>
      <ul class="m-0 list-none p-0" aria-label={t().moments.title}>
        <For each={moments(props.notes)}>
          {(note) => (
            <li class={ITEM}>
              <span class={ITEM_TEXT}>
                <Show when={kind(note)}>
                  <strong class="text-strong">{kind(note)}.</strong>{" "}
                </Show>
                {note.content_md.trim()}
              </span>
              <Citation atMs={note.timestamp_ms} kind={note.tag ?? "note"} onSeek={props.onSeek} />
            </li>
          )}
        </For>
      </ul>
    </Show>
  );
}
