import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";

/** Takes the place of missing content: what happened, what is kept, then the way out. An error is an alert. */
export function StateCard(props: { title: string; text: string; role?: "alert"; children?: JSX.Element }) {
  return (
    <section class="state-card" role={props.role}>
      <h2>{props.title}</h2>
      <p>{props.text}</p>
      <Show when={props.children}>
        <div class="state-actions">{props.children}</div>
      </Show>
    </section>
  );
}
