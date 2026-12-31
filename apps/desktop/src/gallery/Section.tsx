import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";

export function Section(props: { id: string; title: string; note?: string; children: JSX.Element }) {
  return (
    <section class="g-section" id={props.id} aria-labelledby={`${props.id}-title`}>
      <h2 id={`${props.id}-title`}>{props.title}</h2>
      <Show when={props.note}>{(note) => <p class="g-note">{note()}</p>}</Show>
      {props.children}
    </section>
  );
}

export function Specimen(props: { label: string; children: JSX.Element }) {
  return (
    <div class="g-specimen">
      <span class="g-label">{props.label}</span>
      <div class="g-row">{props.children}</div>
    </div>
  );
}
