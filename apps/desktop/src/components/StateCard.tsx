import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";
import { CARD } from "./card";

/** Takes the place of missing content: what happened, what is kept, then the way out. An error is an alert. */
export function StateCard(props: { title: string; text: string; role?: "alert"; children?: JSX.Element }) {
  return (
    <section class={`${CARD} grid gap-3.5`} role={props.role}>
      <h2 class="text-heading">{props.title}</h2>
      <p>{props.text}</p>
      <Show when={props.children}>
        <div class="flex flex-wrap gap-2">{props.children}</div>
      </Show>
    </section>
  );
}
