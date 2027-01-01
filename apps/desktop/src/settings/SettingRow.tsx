import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";
import { CARD } from "../components/card";
import { FIELD_ERROR } from "../components/Field";
import { Icon } from "../components/Icon";
import { Notice } from "../components/Notice";

/** The sections of one tab. */
export const PAGE = "flex flex-col gap-8";
/** The one line that explains a section or a row. */
export const HELP = "text-meta text-text-muted";
/** A short state beside a control: saved, installed. */
export const STATUS = "inline-flex items-center gap-1.5 text-control empty:absolute";

/** Rows on one surface, told apart by hairlines. */
export function Rows(props: { children: JSX.Element }) {
  return <div class={`${CARD} set-list p-0!`}>{props.children}</div>;
}

/** A title, one line about it, then its content. */
export function Section(props: { id: string; title: string; hint?: string; children: JSX.Element }) {
  return (
    <section class="flex flex-col gap-3" aria-labelledby={props.id}>
      <div class="flex flex-col gap-1">
        <h2 id={props.id} class="text-heading">
          {props.title}
        </h2>
        <Show when={props.hint}>
          <p class={HELP}>{props.hint}</p>
        </Show>
      </div>
      {props.children}
    </section>
  );
}

/** Label and one line of help on the left, the control on the right, anything longer below. The control goes under
    the label once the two no longer fit on one line. */
export function SettingRow(props: {
  label?: JSX.Element;
  /** Names the control: give it `aria-labelledby`. */
  id?: string;
  help?: JSX.Element;
  children?: JSX.Element;
  below?: JSX.Element;
}) {
  return (
    <div class="flex flex-wrap items-center gap-x-4 gap-y-2 border-border-hairline px-5.5 py-4 not-first:border-t">
      <div class="min-w-0 flex-[1_1_14rem]">
        <Show when={props.label}>
          <span class="block text-label" id={props.id}>
            {props.label}
          </span>
        </Show>
        <Show when={props.help}>
          <p class={HELP} id={props.id ? `${props.id}-help` : undefined}>
            {props.help}
          </p>
        </Show>
      </div>
      <Show when={props.children}>
        {/* The lists and the fields share one width, whatever they say. */}
        <div class="flex max-w-full min-w-0 flex-wrap items-center gap-2 **:data-[slot=select-trigger]:w-60 **:data-[slot=select-trigger]:max-w-full">
          {props.children}
        </div>
      </Show>
      <Show when={props.below}>
        <div class="flex min-w-0 basis-full flex-col gap-2 empty:hidden">{props.below}</div>
      </Show>
    </div>
  );
}

/** What to know before going on: a mark and a sentence. In ink when something will not work, muted otherwise. */
export function RowWarning(props: { muted?: boolean; role?: "status" | "alert"; children: JSX.Element }) {
  return (
    <p
      class={`flex items-start gap-2 [&>.icon]:mt-0.5 ${props.muted ? HELP : "text-control"}`}
      role={props.role}
    >
      <Icon name="triangle-alert" />
      <span class="min-w-0">{props.children}</span>
    </p>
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
