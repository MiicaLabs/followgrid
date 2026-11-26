import { Button } from "@ui-sdk/solid/button";
import { createSignal, For, Show } from "solid-js";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import { dispatchExpecting, errorMessage } from "../ipc";

interface ActionCardsProps {
  cards: ActionCardDto[];
  onCard: (card: ActionCardDto) => void;
}

/** The only place an action can be approved or rejected. */
export function ActionCards(props: ActionCardsProps) {
  const [error, setError] = createSignal<string | null>(null);

  const decide = async (card: ActionCardDto, type: "action_approve" | "action_reject") => {
    try {
      const reply = await dispatchExpecting({ type, action_id: card.id }, "action_card");
      props.onCard(reply.data);
      setError(null);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  return (
    <section class="actions" aria-label="Action review">
      <h2>Actions to review</h2>
      <ul>
        <For each={props.cards} fallback={<li class="empty">Nothing to review</li>}>
          {(card) => (
            <li class="card" data-state={card.state}>
              <div class="card-head">
                <strong>{card.title}</strong>
                <span class="card-kind">{card.kind}</span>
              </div>
              <Show when={card.source_quote}>{(quote) => <blockquote>{quote()}</blockquote>}</Show>
              <Show when={card.last_error}>{(message) => <p class="error">{message()}</p>}</Show>
              <Show
                when={card.state === "pending_review"}
                fallback={<span class="card-state">{card.state.replace("_", " ")}</span>}
              >
                <div class="card-buttons">
                  <Button class="approve" onClick={() => decide(card, "action_approve")}>
                    Approve
                  </Button>
                  <Button class="reject" onClick={() => decide(card, "action_reject")}>
                    Reject
                  </Button>
                </div>
              </Show>
            </li>
          )}
        </For>
      </ul>
      <Show when={error()}>{(message) => <p class="error">{message()}</p>}</Show>
    </section>
  );
}
