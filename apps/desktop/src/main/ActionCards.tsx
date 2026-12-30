import { Button } from "@ui-sdk/solid/button";
import { createMemo, createSignal, For, Show } from "solid-js";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import { ActionCardView, lineOf } from "../components/ActionCardView";
import { stateWords } from "../components/StatePill";
import { dispatchExpecting, errorMessage } from "../ipc";
import { t } from "../i18n";
import { actionBannerSummary, keepPlace, kindOf, nextWaiting } from "./actionView";
import { ActionsToCome } from "./Preparation";

type Decision = "action_approve" | "action_reject";

/**
 * The decisions taken on one page, the only place an action is approved or rejected: one at a time per card,
 * with when each was taken, what was refused and what to announce.
 */
export function createDecisions(onCard: (card: ActionCardDto) => void) {
  const [times, setTimes] = createSignal(new Map<string, number>());
  const [errors, setErrors] = createSignal(new Map<string, string>());
  const [said, setSaid] = createSignal("");
  const busy = new Set<string>();

  /** `true` once the daemon recorded it. */
  const decide = async (card: ActionCardDto, type: Decision): Promise<boolean> => {
    if (busy.has(card.id)) return false;
    busy.add(card.id);
    setErrors((current) => new Map([...current].filter(([id]) => id !== card.id)));
    try {
      const reply = await dispatchExpecting({ type, action_id: card.id }, "action_card");
      const at = Date.now();
      setTimes((current) => new Map(current).set(card.id, at));
      const kind = t().actions.kinds[kindOf(card.kind).id];
      setSaid(`${kind} · ${lineOf(card, true).text} : ${stateWords(reply.data.state, at)}`);
      onCard(reply.data);
      return true;
    } catch (failure) {
      setErrors((current) => new Map(current).set(card.id, errorMessage(failure)));
      return false;
    } finally {
      busy.delete(card.id);
    }
  };

  return { decide, said, at: (id: string) => times().get(id), error: (id: string) => errors().get(id) };
}

/** Moves the focus on once a decision took the buttons away, unless the person went elsewhere meanwhile. */
export function focusAfter(root: HTMLElement, id: string, selector: string) {
  const from = root.querySelector(`[data-card="${CSS.escape(id)}"]`);
  setTimeout(() => {
    const now = document.activeElement;
    if (now && now !== document.body && !from?.contains(now)) return;
    root.querySelector<HTMLElement>(selector)?.focus();
  });
}

/** Approve, named after what is approved, and dismiss; a failed card can only be approved again. */
export function DecisionButtons(props: { card: ActionCardDto; onDecide: (type: Decision) => void }) {
  // The second click of a double click would land on whatever took the first button's place.
  const once = (type: Decision) => (event: MouseEvent) => {
    if (event.detail < 2) props.onDecide(type);
  };
  return (
    <>
      <Button data-variant="solid" onClick={once("action_approve")}>
        {t().actions.approve[kindOf(props.card.kind).id]}
      </Button>
      <Show when={props.card.state === "pending_review"}>
        <Button data-variant="ghost" onClick={once("action_reject")}>
          {t().actions.reject}
        </Button>
      </Show>
    </>
  );
}

/** The way from the notes to the follow-up actions. */
export function ActionBanner(props: { cards: ActionCardDto[]; onOpen: () => void }) {
  const summary = createMemo(() => actionBannerSummary(props.cards));
  const kinds = createMemo(() => summary().pendingKinds.map((kind) => t().actions.bannerKinds[kind]).join(" · "));
  return (
    <Show when={summary().total > 0}>
      <section class="banner todo-banner" aria-label={t().actions.label}>
        <p>
          <strong>
            {summary().waiting > 0 ? t().actions.bannerWaiting(summary().waiting) : t().actions.bannerTotal(summary().total)}
          </strong>
          <span>{[t().actions.bannerBy, kinds()].filter(Boolean).join(" · ")}</span>
        </p>
        <Button data-size="sm" onClick={props.onOpen}>
          {t().actions.open}
        </Button>
      </section>
    </Show>
  );
}

interface ActionCardsProps {
  cards: ActionCardDto[];
  /** The meeting is still being prepared: with no card yet, the rail shows what will come. */
  preparing?: boolean;
  onCard: (card: ActionCardDto) => void;
}

/** The follow-up actions of a meeting. */
export function ActionCards(props: ActionCardsProps) {
  let section: HTMLElement | undefined;
  const decisions = createDecisions((card) => props.onCard(card));
  const cards = createMemo<ActionCardDto[]>((shown) => keepPlace(shown ?? [], props.cards));
  const waiting = () => cards().filter((card) => card.state === "pending_review").length;

  const decide = async (card: ActionCardDto, type: Decision) => {
    if (!(await decisions.decide(card, type))) return;
    const next = nextWaiting(cards(), card.id);
    focusAfter(section!, card.id, next ? `[data-card="${CSS.escape(next)}"]` : "h2");
  };

  return (
    <Show when={!props.preparing || props.cards.length > 0} fallback={<ActionsToCome />}>
      <section class="actions" aria-label={t().actions.label} ref={(element) => (section = element)}>
        <h2 tabindex="-1">
          {t().actions.title}
          <Show when={waiting() > 0}>
            <span class="count">{waiting()}</span>
          </Show>
        </h2>
        <p class="hint">{t().actions.hint}</p>
        <ul>
          <For each={cards()} keyed={(card) => card.id} fallback={<li class="empty">{t().actions.none}</li>}>
            {(card) => (
              <ActionCardView
                card={card()}
                at={decisions.at(card().id)}
                error={decisions.error(card().id)}
                actions={
                  card().state === "pending_review" || card().state === "failed" ? (
                    <DecisionButtons card={card()} onDecide={(type) => void decide(card(), type)} />
                  ) : undefined
                }
              />
            )}
          </For>
        </ul>
        <p class="sr-only" role="status">
          {decisions.said()}
        </p>
      </section>
    </Show>
  );
}
