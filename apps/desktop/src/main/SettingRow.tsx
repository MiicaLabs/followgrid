import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import type { JSX } from "@solidjs/web";
import { For, Show } from "solid-js";
import { t } from "../i18n";
import { Icon } from "../components/Icon";
import { Notice } from "../components/Notice";

/** One surface per section; its rows are told apart by hairlines. */
export function Section(props: { id: string; title?: string; hint?: string; children: JSX.Element }) {
  return (
    <section class="set-section" aria-labelledby={props.title ? props.id : undefined}>
      <Show when={props.title}>
        <h2 id={props.id}>{props.title}</h2>
      </Show>
      <Show when={props.hint}>
        <p class="set-help">{props.hint}</p>
      </Show>
      <div class="surface set-list">{props.children}</div>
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

export function RowSelect(props: {
  value: string;
  /** `note` ends the line in the menu; `first` starts a group. */
  items: { value: string; label: string; note?: string; first?: boolean; disabled?: boolean }[];
  onChange: (value: string) => void;
  labelledBy: string;
  describedBy?: string;
  invalid?: boolean;
  disabled?: boolean;
  placeholder?: string;
}) {
  return (
    <Select
      // No choice yet is null to the select, which then shows the placeholder.
      value={props.value || null}
      items={props.items}
      disabled={props.disabled}
      aria-invalid={props.invalid ? "true" : undefined}
      aria-describedby={props.describedBy}
      onValueChange={(value) => value !== null && props.onChange(value as string)}
    >
      <SelectTrigger aria-labelledby={props.labelledBy} aria-describedby={props.describedBy}>
        <SelectValue placeholder={props.placeholder} />
      </SelectTrigger>
      <SelectContent>
        <For each={props.items}>
          {(item) => (
            <SelectItem value={item.value} disabled={item.disabled} data-first={item.first ? "" : undefined}>
              <Show when={item.note} fallback={item.label}>
                <span class="select-line">
                  <span>{item.label}</span>
                  <span>{item.note}</span>
                </span>
              </Show>
            </SelectItem>
          )}
        </For>
      </SelectContent>
    </Select>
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
        <p id={props.id} class="field-error" role="alert">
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

/** Everything past the one line a row may show. */
export function Details(props: { label?: string; open?: boolean; children: JSX.Element }) {
  return (
    <details class="set-more" open={props.open}>
      <summary>{props.label ?? t().settings.details}</summary>
      <div>{props.children}</div>
    </details>
  );
}
