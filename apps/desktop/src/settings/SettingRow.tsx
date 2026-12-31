import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";
import { CARD } from "../components/card";
import { FIELD_ERROR } from "../components/Field";
import { Icon } from "../components/Icon";
import { Notice } from "../components/Notice";

/** One surface per section; its rows are told apart by hairlines. */
export function Section(props: { id: string; title?: string; hint?: string; children: JSX.Element }) {
  return (
    <section class="set-section" aria-labelledby={props.title ? props.id : undefined}>
      <Show when={props.title}>
        <h2 id={props.id} class="text-heading">{props.title}</h2>
      </Show>
      <Show when={props.hint}>
        <p class="set-help">{props.hint}</p>
      </Show>
      <div class={`${CARD} set-list`}>{props.children}</div>
    </section>
  );
}

/** Label and one line of help on the left, the control at its own width on the right, anything longer below. */
export function SettingRow(props: {
  label?: JSX.Element;
  /** Names the control: give it `aria-labelledby`. */
  id?: string;
  help?: JSX.Element;
  children?: JSX.Element;
  below?: JSX.Element;
}) {
  return (
    <div class="set-row">
      <div class="set-text">
        <Show when={props.label}>
          <span class="set-label" id={props.id}>
            {props.label}
          </span>
        </Show>
        <Show when={props.help}>
          <p class="set-help" id={props.id ? `${props.id}-help` : undefined}>
            {props.help}
          </p>
        </Show>
      </div>
      <Show when={props.children}>
        <div class="set-control">{props.children}</div>
      </Show>
      <Show when={props.below}>
        <div class="set-below">{props.below}</div>
      </Show>
    </div>
  );
}

/** A refusal: the sentence that words it, and the raw message when the sentence cannot say the cause. */
export interface Failure {
  message: string;
  details: string | null;
}

export function FieldError(props: { id?: string; failure: Failure; onRetry?: () => void }) {
  return (
    <Show
      when={props.failure.details !== null || props.onRetry}
      fallback={
        <p id={props.id} class={FIELD_ERROR} role="alert">
          <Icon name="circle-alert" size={14} />
          {props.failure.message}
        </p>
      }
    >
      <Notice id={props.id} role="alert" details={props.failure.details} onRetry={props.onRetry}>
        {props.failure.message}
      </Notice>
    </Show>
  );
}
