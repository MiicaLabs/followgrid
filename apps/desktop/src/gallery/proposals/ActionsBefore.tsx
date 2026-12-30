// The action cards as they were, frozen for the "Avant" sides.
import { Button } from "@ui-sdk/solid/button";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import type { JSX } from "@solidjs/web";
import { For, Show } from "solid-js";
import { Notice } from "../../components/Notice";
import { StatePill } from "../../components/StatePill";
import { t } from "../../i18n";
import { kindOf, previewOf } from "../../main/actionView";
import { was } from "./before-strings";

/** One card as it showed a payload: the destination, one subject and one text. */
export function BeforeActionCard(props: { card: ActionCardDto; actions?: JSX.Element }) {
  const kind = () => kindOf(props.card.kind).id;
  const preview = () => previewOf(props.card.payload_json);
  const target = () => {
    const destination = preview().destination;
    if (!destination) return props.card.title;
    return kind() === "email" ? t().actions.to(destination) : destination;
  };
  return (
    <li class="action-card" data-state={props.card.state}>
      <div class="action-card-head">
        <div class="action-card-title">
          <strong>{t().actions.kinds[kind()]}</strong>
          <span class="action-card-kind">{target()}</span>
        </div>
        <StatePill state={props.card.state} />
      </div>
      <div class="action-card-preview">
        <Show when={preview().raw} fallback={<strong>{preview().heading ?? props.card.title}</strong>}>
          {(raw) => <pre class="action-card-payload">{raw()}</pre>}
        </Show>
        <Show when={preview().excerpt}>{(excerpt) => <p>{excerpt()}</p>}</Show>
      </div>
      <Show when={props.card.source_quote}>{(quote) => <blockquote class="action-card-quote">{quote()}</blockquote>}</Show>
      <Show when={props.card.last_error}>{(message) => <Notice role="alert">{message()}</Notice>}</Show>
      <Show when={props.actions}>
        <div class="action-card-buttons">{props.actions}</div>
      </Show>
    </li>
  );
}

export const BeforeActionList = (props: { cards: ActionCardDto[] }) => (
  <ul>
    <For each={props.cards} fallback={<li class="empty">{t().actions.none}</li>}>
      {(card) => (
        <BeforeActionCard
          card={card}
          actions={
            <>
              <Button data-variant="solid">{was.actions.approve}</Button>
              <Button data-variant="ghost">{t().actions.reject}</Button>
            </>
          }
        />
      )}
    </For>
  </ul>
);

export const BeforeActionCards = (props: { cards: ActionCardDto[] }) => (
  <section class="actions" aria-label={t().actions.label}>
    <h2>
      {t().actions.title}
      <Show when={props.cards.length > 0}>
        <span class="count">{props.cards.length}</span>
      </Show>
    </h2>
    <p class="hint">{was.actions.hint}</p>
    <BeforeActionList cards={props.cards} />
  </section>
);
