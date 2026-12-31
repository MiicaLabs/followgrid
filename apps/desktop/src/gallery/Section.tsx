import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";

export function Section(props: { id: string; title: string; note?: string; children: JSX.Element }) {
  return (
    <section class="flex scroll-mt-4 flex-col gap-4" id={props.id} aria-labelledby={`${props.id}-title`}>
      <h2 class="text-heading" id={`${props.id}-title`}>{props.title}</h2>
      <Show when={props.note}>{(note) => <p class="text-meta text-text-muted">{note()}</p>}</Show>
      {props.children}
    </section>
  );
}

export function Specimen(props: { label: string; children: JSX.Element }) {
  return (
    <div class="flex flex-col gap-2 border-t border-border-hairline py-3">
      <span class="text-caption text-text-secondary">{props.label}</span>
      <div class="flex flex-wrap items-center gap-3">{props.children}</div>
    </div>
  );
}
