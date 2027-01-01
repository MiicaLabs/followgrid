import { Button } from "@ui-sdk/solid/button";
import { createMemo, createSignal, For, Show } from "solid-js";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import { ActionCardView } from "../components/ActionCardView";
import { Icon } from "../components/Icon";
import { dispatchExpecting, errorMessage } from "../ipc";
import { t } from "../i18n";
import { Notice } from "../components/Notice";
import { actionBannerSummary } from "./actionView";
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
                    <Button data-variant="solid" onClick={() => decide(card, "action_approve")}>
                      {t().actions.approve}
                    </Button>
                    <Button data-variant="ghost" onClick={() => decide(card, "action_reject")}>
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

/** Compact follow-up banner shown above the summary when the side rail collapses. */
export function ActionBanner(props: { cards: ActionCardDto[]; onOpen: () => void }) {
  const summary = createMemo(() => actionBannerSummary(props.cards));
  const kinds = createMemo(() => summary().pendingKinds.map((kind) => t().actions.bannerKinds[kind]).join(" · "));
  return (
    <Show when={summary().total > 0}>
      <section class="actions-banner" aria-label={t().actions.label}>
        <Icon name="square-check" />
        <strong class="actions-banner-title">
          {summary().waiting > 0 ? t().actions.bannerWaiting(summary().waiting) : t().actions.bannerTotal(summary().total)}
        </strong>
        <Show when={kinds()}>
          {(label) => <span class="actions-banner-kinds">{label()}</span>}
        </Show>
        <Button data-size="sm" onClick={props.onOpen}>
          {t().actions.open}
        </Button>
      </section>
    </Show>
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
