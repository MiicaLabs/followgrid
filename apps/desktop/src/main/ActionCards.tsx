import { Button } from "@ui-sdk/solid/button";
import { createSignal, For, Show } from "solid-js";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import { ActionCardView } from "../components/ActionCardView";
import { dispatchExpecting, errorMessage } from "../ipc";
import { t } from "../i18n";
import { Notice } from "../components/Notice";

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
    <section class="actions" aria-label={t().actions.label}>
      <h2>{t().actions.title}</h2>
      <ul>
        <For each={props.cards} fallback={<li class="empty">{t().actions.none}</li>}>
          {(card) => (
            <ActionCardView
              card={card}
              actions={
                card.state === "pending_review" ? (
                  <>
                    <Button data-variant="solid" onClick={() => decide(card, "action_approve")}>
                      {t().actions.approve}
                    </Button>
                    <Button onClick={() => decide(card, "action_reject")}>{t().actions.reject}</Button>
                  </>
                ) : undefined
              }
            />
          )}
        </For>
      </ul>
      <Show when={error()}>
        {(message) => (
          <Notice role="alert">
            {message()}
          </Notice>
        )}
      </Show>
    </section>
  );
}
