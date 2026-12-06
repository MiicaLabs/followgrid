import { Button } from "@ui-sdk/solid/button";
import { createSignal, For, Show } from "solid-js";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import { ActionCardView } from "../components/ActionCardView";
import { Icon } from "../components/Icon";
import { dispatchExpecting, errorMessage } from "../ipc";
import { t } from "../i18n";
import { Notice } from "../components/Notice";
import { RailSkeleton } from "./Preparation";

interface ActionCardsProps {
  cards: ActionCardDto[];
  /** The meeting is still being prepared: with no card yet, the rail shows what will come. */
  preparing?: boolean;
  onCard: (card: ActionCardDto) => void;
}

/** The cards of one list, each with its decision buttons while it waits. The only place an action is approved or rejected. */
export function ActionList(props: { cards: ActionCardDto[]; onCard: (card: ActionCardDto) => void }) {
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
    <>
      <ul>
        <For each={props.cards} fallback={<li class="empty">{t().actions.none}</li>}>
          {(card) => (
            <ActionCardView
              card={card}
              actions={
                card.state === "pending_review" ? (
                  <>
                    <Button data-variant="solid" data-size="sm" onClick={() => decide(card, "action_approve")}>
                      {t().actions.approve}
                    </Button>
                    <Button data-variant="ghost" data-size="sm" onClick={() => decide(card, "action_reject")}>
                      {t().actions.reject}
                    </Button>
                  </>
                ) : undefined
              }
            />
          )}
        </For>
      </ul>
      <Show when={error()}>{(message) => <Notice role="alert">{message()}</Notice>}</Show>
    </>
  );
}

/** The follow-up rail of a meeting. */
export function ActionCards(props: ActionCardsProps) {
  return (
    <Show when={!props.preparing || props.cards.length > 0} fallback={<RailSkeleton />}>
      <section class="actions" aria-label={t().actions.label}>
        <h2>
          <Icon name="square-check" />
          {t().actions.title}
          <Show when={props.cards.length > 0}>
            <span class="rail-count">{props.cards.length}</span>
          </Show>
        </h2>
        <p class="hint">{t().actions.hint}</p>
        <ActionList cards={props.cards} onCard={props.onCard} />
      </section>
    </Show>
  );
}
