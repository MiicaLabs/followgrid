import { createEffect, createSignal, For, onSettled, Show } from "solid-js";
import { AudioOrb } from "../components/AudioOrb";
import type { MeetingRow } from "./meetingGroups";

/** Both voices alike: nothing is known of who spoke. */
const NEUTRAL = 50;

/** A meeting in the list: its orb, its title, then its time, length and state. */
export function MeetingItem(props: {
  meeting: MeetingRow;
  selected: boolean;
  onSelect: (id: string) => void;
  /** The row of a transcribed meeting is on screen. */
  onSeen: (id: string) => void;
}) {
  let row!: HTMLButtonElement;
  const [seen, setSeen] = createSignal(false);
  onSettled(() => {
    const observer = new IntersectionObserver((entries) => {
      if (entries.some((entry) => entry.isIntersecting)) setSeen(true);
    });
    observer.observe(row);
    return () => observer.disconnect();
  });
  createEffect(
    () => (seen() && props.meeting.transcribed ? props.meeting.id : null),
    (id) => {
      if (id !== null) props.onSeen(id);
    },
  );
  return (
    <button
      type="button"
      ref={(element) => (row = element)}
      class="meeting grid w-full cursor-default grid-cols-[30px_minmax(0,1fr)] items-center gap-3 rounded-group border-0 bg-transparent px-3 py-2.25 text-left font-inter text-text-primary hover:bg-fill-hover data-selected:bg-surface-canvas data-selected:shadow-segment"
      data-selected={props.selected ? "" : undefined}
      aria-current={props.selected ? "true" : undefined}
      onClick={() => props.onSelect(props.meeting.id)}
    >
      <AudioOrb share={props.meeting.share ?? NEUTRAL} size={30} state={props.meeting.orb} />
      <span class="min-w-0">
        <span class="block truncate text-label" title={props.meeting.label}>
          {props.meeting.label}
        </span>
        <span class="line-clamp-2 text-detail text-text-muted tabular-nums">{props.meeting.detail}</span>
        <Show when={props.meeting.preparing}>
          {(steps) => (
            <span class="mt-1 grid grid-cols-3 gap-0.5" aria-hidden="true">
              <For each={steps()}>
                {(fill) => (
                  <span class="h-0.75 bg-fill-lane">
                    <span class="block h-full bg-text-primary" style={{ width: `${fill * 100}%` }} />
                  </span>
                )}
              </For>
            </span>
          )}
        </Show>
      </span>
    </button>
  );
}
