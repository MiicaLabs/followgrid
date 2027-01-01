import type { ActionCardDto } from "@followgrid/protocol-ts";
import type { JSX } from "@solidjs/web";
import { createMemo, For, Show } from "solid-js";
import { CARD } from "../components/card";
import { t } from "../i18n";
import { contentOf, type Field, kindOf, type Line, plain, previewOf } from "./actionView";
import { Notice } from "../components/Notice";
import { StatePill } from "../components/StatePill";

interface ActionCardViewProps {
  card: ActionCardDto;
  /** Buttons shown while the card can still be decided. */
  actions?: JSX.Element;
  /** When it was decided on this page. */
  at?: number;
  /** The raw message of a decision the app could not record. */
  error?: string;
}

/** Who an e-mail is for, else where the action goes; a queue row prefers the subject. */
export function lineOf(card: ActionCardDto, subject: boolean): Line {
  const { destination, destinationKey, heading } = previewOf(card.payload_json);
  const addressed = destinationKey === "to" || destinationKey === "recipient";
  if (kindOf(card.kind).id === "email" && addressed && destination) return { text: t().actions.to(destination), destination: true };
  if (subject && heading) return { text: heading, destination: false };
  return destination ? { text: destination, destination: true } : { text: plain(card.title), destination: false };
}

const labelOf = (key: string): string => {
  const known = t().actions.fields;
  return Object.hasOwn(known, key) ? known[key as keyof typeof known] : plain(key);
};

function Fields(props: { fields: Field[] }) {
  return (
    <Show when={props.fields.length > 0}>
      <dl class="m-0 grid grid-cols-[9em_minmax(0,1fr)] gap-x-3 gap-y-1">
        <For each={props.fields}>
          {(field) => (
            <>
              <dt class="text-text-secondary">{labelOf(field.key)}</dt>
              <dd class="m-0 whitespace-pre-wrap">{field.value || t().actions.blank}</dd>
            </>
          )}
        </For>
      </dl>
    </Show>
  );
}

/** Everything a person approves, as text: the card's title, the recipients, the text, then any other key. */
export function ActionContent(props: { card: ActionCardDto; line: Line; class: string }) {
  const content = createMemo(() => contentOf(props.card, props.line));
  const first = () => [
    ...(content().title === null ? [] : [{ key: "action_title", value: content().title!, nested: false }]),
    ...content().recipients,
  ];
  return (
    <div class={`flex flex-col gap-1 text-meta wrap-anywhere ${props.class}`}>
      <Fields fields={first()} />
      <Show when={content().heading}>{(heading) => <strong class="text-label">{heading()}</strong>}</Show>
      <Show when={content().excerpt}>{(excerpt) => <p class="whitespace-pre-line">{excerpt()}</p>}</Show>
      <Fields fields={content().fields} />
      <Show when={content().raw}>{(raw) => <pre class="m-0 whitespace-pre-wrap text-text-secondary">{raw()}</pre>}</Show>
      <Show when={content().empty}>
        <p class="text-text-secondary">{t().actions.noContent}</p>
      </Show>
    </div>
  );
}

/** The words of the call an action comes from. */
export function SourceQuote(props: { children: string }) {
  return (
    <blockquote class="m-0 border-0 border-l-2 border-border-control pl-3 text-meta wrap-anywhere text-text-secondary">
      {props.children}
    </blockquote>
  );
}

/** What stopped a card: a failure it carries, or a decision just refused. The buttons are the retry. */
export function ActionProblems(props: { card: ActionCardDto; error?: string }) {
  return (
    <>
      <Show when={props.card.state === "failed"}>
        <Notice role="status" details={props.card.last_error}>
          {t().actions.failed}
        </Notice>
      </Show>
      <Show when={props.error}>
        {(message) => (
          <Notice role="alert" details={message()}>
            {t().actions.notDecided}
          </Notice>
        )}
      </Show>
    </>
  );
}

/** One proposed action. Rendered as a list item, focusable so a decision can lead to the next one. */
export function ActionCardView(props: ActionCardViewProps) {
  const kind = () => kindOf(props.card.kind);
  const line = createMemo(() => lineOf(props.card, false));
  return (
    <li
      // Reached after a decision, it clears the toolbar and the player.
      class={`${CARD} action-card flex scroll-mt-14 scroll-mb-22 list-none flex-col gap-3`}
      data-state={props.card.state}
      data-card={props.card.id}
      tabindex="-1"
      aria-label={`${t().actions.kinds[kind().id]} · ${line().text}`}
    >
      <div class="flex items-start gap-2.5">
        <div class="flex min-w-0 flex-1 flex-col">
          <strong class="text-label">{t().actions.kinds[kind().id]}</strong>
          <span class="text-meta wrap-anywhere text-text-secondary">{line().text}</span>
        </div>
        <StatePill state={props.card.state} at={props.at} />
      </div>
      <ActionContent class="rounded-control bg-surface-sidebar px-3 py-2.5" card={props.card} line={line()} />
      <Show when={props.card.source_quote}>{(quote) => <SourceQuote>{plain(quote())}</SourceQuote>}</Show>
      <ActionProblems card={props.card} error={props.error} />
      <Show when={props.actions}>
        <div class="flex gap-1">{props.actions}</div>
      </Show>
    </li>
  );
}
