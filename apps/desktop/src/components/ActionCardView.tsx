import type { ActionCardDto } from "@followgrid/protocol-ts";
import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";
import { t } from "../i18n";
import { kindOf, previewOf } from "../main/actionView";
import { Notice } from "./Notice";
import { StatePill } from "./StatePill";

interface ActionCardViewProps {
  card: ActionCardDto;
  /** Buttons shown while the card can still be decided. */
  actions?: JSX.Element;
  /** When it was decided on this page. */
  at?: number;
  /** The raw message of a decision the app could not record. */
  error?: string;
}

/** Who an e-mail is for, else what the action is about. */
export function actionLine(card: ActionCardDto): string {
  const { destination, heading } = previewOf(card.payload_json);
  if (kindOf(card.kind).id === "email" && destination) return t().actions.to(destination);
  return heading ?? destination ?? card.title;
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
  const preview = () => previewOf(props.card.payload_json);
  // An e-mail is addressed; a note or a task names where it goes.
  const target = () => {
    const destination = preview().destination;
    if (!destination) return props.card.title;
    return kind().id === "email" ? t().actions.to(destination) : destination;
  };
  return (
    <li
      class="action-card"
      data-state={props.card.state}
      data-card={props.card.id}
      tabindex="-1"
      aria-label={`${t().actions.kinds[kind().id]} · ${target()}`}
    >
      <div class="action-card-head">
        <div class="action-card-title">
          <strong>{t().actions.kinds[kind().id]}</strong>
          <span class="action-card-kind">{target()}</span>
        </div>
        <StatePill state={props.card.state} at={props.at} />
      </div>
      <div class="action-card-preview">
        <Show when={preview().raw} fallback={<strong>{preview().heading ?? props.card.title}</strong>}>
          {(raw) => <pre class="action-card-payload">{raw()}</pre>}
        </Show>
        <Show when={preview().excerpt}>{(excerpt) => <p>{excerpt()}</p>}</Show>
      </div>
      <Show when={props.card.source_quote}>{(quote) => <blockquote class="action-card-quote">{quote()}</blockquote>}</Show>
      <ActionProblems card={props.card} error={props.error} />
      <Show when={props.actions}>
        <div class="action-card-buttons">{props.actions}</div>
      </Show>
    </li>
  );
}
