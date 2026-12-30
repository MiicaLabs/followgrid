// The action cards as they were, frozen for the "Avant" sides.
import { Button } from "@ui-sdk/solid/button";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import { For, Show } from "solid-js";
import { ActionCardView } from "../../components/ActionCardView";
import { t } from "../../i18n";
import { was } from "./before-strings";

export const BeforeActionList = (props: { cards: ActionCardDto[] }) => (
  <ul>
    <For each={props.cards} fallback={<li class="empty">{t().actions.none}</li>}>
      {(card) => (
        <ActionCardView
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
