import type { ActionCardDto } from "@followgrid/protocol-ts";
import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";
import { t } from "../i18n";
import { kindOf, previewOf } from "../main/actionView";
import { Icon } from "./Icon";
import { Notice } from "./Notice";
import { StatePill } from "./StatePill";

interface ActionCardViewProps {
  card: ActionCardDto;
  /** Buttons shown while the card waits for a decision. */
  actions?: JSX.Element;
}

/** One proposed action. Rendered as a list item. */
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
    <li class="action-card" data-state={props.card.state}>
      <div class="action-card-head">
        <span class="icon-plate" aria-hidden="true">
          <Icon name={kind().icon} />
        </span>
        <div class="action-card-title">
          <strong>{t().actions.kinds[kind().id]}</strong>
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
      <Show when={props.card.last_error}>
        {(message) => (
          <Notice role="alert">
            {message()}
          </Notice>
        )}
      </Show>
      <Show when={props.actions}>
        <div class="action-card-buttons">{props.actions}</div>
      </Show>
    </li>
  );
}
