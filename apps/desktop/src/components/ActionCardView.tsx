import type { ActionCardDto } from "@followgrid/protocol-ts";
import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";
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
  return (
    <li class="action-card" data-state={props.card.state}>
      <div class="action-card-head">
        <span class="icon-plate" aria-hidden="true">
          <Icon name="send" size={20} />
        </span>
        <div class="action-card-title">
          <strong>{props.card.title}</strong>
          <span class="action-card-kind">{props.card.kind}</span>
        </div>
        <StatePill state={props.card.state} />
      </div>
      <Show when={props.card.source_quote}>{(quote) => <blockquote class="action-card-quote">{quote()}</blockquote>}</Show>
      <pre class="action-card-payload">{props.card.payload_json}</pre>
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
