import { Accordion, AccordionPanel, AccordionHeader, AccordionItem, AccordionTrigger } from "@ui-sdk/solid/accordion";
import { createEffect, createSignal, For, Show } from "solid-js";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import { Button } from "../components/Button";
import { CARD } from "../components/card";
import { EmptyPage } from "../components/EmptyPage";
import { ActionContent, ActionProblems, lineOf, SourceQuote } from "./ActionCardView";
import { COLUMN, PageHead } from "../components/PageHead";
import { Notice } from "../components/Notice";
import { stateWords } from "../components/StatePill";
import { errorMessage, listActionCards } from "../ipc";
import { displayTitle } from "../rules/format";
import { t } from "../i18n";
import { createDecisions, DecisionButtons, focusAfter } from "./ActionCards";
import { keepPlace, kindOf, nextWaiting, plain, queueRows } from "./actionView";

interface QueueMeeting {
  id: string;
  title: string;
  started_at_ms: number;
}

interface ActionsQueueProps {
  /** The meetings with a card waiting, newest first. */
  meetings: QueueMeeting[];
  /** Changes when the daemon says a card moved: the cards are read again. */
  tick: number;
  onOpen: (id: string) => void;
}

/** Rows are parted by a hairline: the card of the meeting is the only box. */
const ROW = "review-row border-0 border-t border-border-hairline px-2";
/** The line of a row, open or closed, waiting or decided. */
const LINE = "flex min-h-10 items-center justify-start gap-2 rounded-control p-2 text-base";
/** The kind and what it is about share a baseline, even once the line wraps. */
const NAME = "flex min-w-0 flex-1 items-baseline gap-2 text-start";
/** One line in a closed row; the open one shows its recipient or subject whole. */
const TARGET =
  "min-w-0 flex-1 truncate text-meta text-text-secondary in-data-open:whitespace-normal in-data-open:wrap-anywhere";

const kindName = (card: ActionCardDto) => t().actions.kinds[kindOf(card.kind).id];

/** Every card waiting for a decision, one row each under its meeting; only the open row can be decided. */
export function ActionsQueue(props: ActionsQueueProps) {
  const [meetings, setMeetings] = createSignal<QueueMeeting[]>([]);
  const [cards, setCards] = createSignal<ActionCardDto[]>([]);
  const [read, setRead] = createSignal(false);
  const [readError, setReadError] = createSignal<string | null>(null);
  // `undefined` until the person opens or closes a row: the first waiting one is open.
  const [picked, setPicked] = createSignal<string | null | undefined>(undefined);
  const decisions = createDecisions((card) =>
    setCards((current) => current.map((existing) => (existing.id === card.id ? card : existing))),
  );
  let root: HTMLElement | undefined;

  const cardsOf = (meeting: string) => cards().filter((card) => card.meeting_id === meeting);
  const inOrder = () => meetings().flatMap((meeting) => cardsOf(meeting.id));
  const open = () => {
    const id = picked();
    return id === undefined ? (inOrder().find((card) => card.state === "pending_review")?.id ?? null) : id;
  };

  let request = 0;
  const load = async (list: QueueMeeting[]) => {
    const mine = ++request;
    const results = await Promise.allSettled(list.map((meeting) => listActionCards(meeting.id)));
    if (mine !== request) return;
    const failed = results.find((result) => result.status === "rejected");
    setReadError(failed?.status === "rejected" ? errorMessage(failed.reason) : null);
    // A meeting that could not be read keeps the rows it had.
    setCards((shown) =>
      queueRows(
        shown,
        results.flatMap((result, i) =>
          result.status === "fulfilled" ? result.value : shown.filter((card) => card.meeting_id === list[i]!.id),
        ),
      ),
    );
    setRead(true);
  };

  // A meeting leaves the props once nothing waits in it; it stays here with its receipts.
  let known: QueueMeeting[] = [];
  createEffect(
    () => ({ waiting: props.meetings.map(({ id, title, started_at_ms }) => ({ id, title, started_at_ms })), tick: props.tick }),
    ({ waiting }) => {
      const gone = known.filter((meeting) => !waiting.some((other) => other.id === meeting.id));
      known = keepPlace(known, [...waiting, ...gone]);
      setMeetings(known);
      void load(known);
    },
  );

  const decide = async (card: ActionCardDto, type: "action_approve" | "action_reject") => {
    if (!(await decisions.decide(card, type))) return;
    const next = nextWaiting(inOrder(), card.id);
    setPicked(next);
    focusAfter(root!, card.id, next ? `[data-card="${CSS.escape(next)}"] [data-slot="accordion-trigger"]` : "h1");
  };

  return (
    <section class="page relative" aria-labelledby="review-title" ref={(element) => (root = element)}>
      <PageHead id="review-title" title={t().actions.queueTitle} focusable>
        <Show when={inOrder().length > 0}>
          <p class="text-meta text-text-secondary">{t().actions.hint}</p>
        </Show>
      </PageHead>
      <div class={`${COLUMN} flex flex-col gap-3 pt-1`}>
        <Show when={readError()}>
          {(message) => (
            <div class="flex flex-col items-start gap-2 [&>.notice]:self-stretch">
              <Notice role="alert" details={message()}>
                {t().actions.notRead}
              </Notice>
              <Button onClick={() => void load(known)}>{t().actions.retry}</Button>
            </div>
          )}
        </Show>
        <Show when={read() && !readError() && inOrder().length === 0}>
          <EmptyPage text={t().actions.queueNone} />
        </Show>
        <For each={meetings().filter((meeting) => cardsOf(meeting.id).length > 0)} keyed={(meeting) => meeting.id}>
          {(meeting) => (
            <section class={`${CARD} p-0!`} aria-labelledby={`review-${meeting().id}`}>
              <div class="flex items-center justify-between gap-3 py-2 pr-2 pl-4">
                <h2 id={`review-${meeting().id}`} class="min-w-0 text-heading wrap-anywhere">
                  {displayTitle(meeting().title, meeting().started_at_ms)}
                </h2>
                <Button class="flex-none" size="sm" onClick={() => props.onOpen(meeting().id)}>
                  {t().actions.openMeeting}
                </Button>
              </div>
              <Accordion
                class="max-w-none border-0"
                collapsible
                value={open() === null ? [] : [open()!]}
                onValueChange={(value) => setPicked(value[0] ?? null)}
              >
                <For each={cardsOf(meeting().id)} keyed={(card) => card.id}>
                  {(card) => (
                    <Show
                      when={card().state === "pending_review"}
                      fallback={
                        <div class={ROW} data-card={card().id}>
                          <div class={`${LINE} transition-opacity starting:opacity-0`}>
                            <span class={NAME}>
                              <strong class="flex-none text-label">{kindName(card())}</strong>
                              <span class={TARGET}>{lineOf(card(), true).text}</span>
                              <span class="flex-none text-meta text-text-secondary">{stateWords(card().state, decisions.at(card().id))}</span>
                            </span>
                          </div>
                        </div>
                      }
                    >
                      <AccordionItem class={ROW} value={card().id} data-card={card().id}>
                        <AccordionHeader>
                          <AccordionTrigger class={LINE}>
                            <span class={NAME}>
                              <strong class="flex-none text-label">{kindName(card())}</strong>
                              <span class={TARGET}>{lineOf(card(), true).text}</span>
                            </span>
                          </AccordionTrigger>
                        </AccordionHeader>
                        <AccordionPanel class="pb-3 text-text-primary">
                          <div class="flex flex-col items-start gap-3 px-2 pt-1">
                            <ActionContent class="min-w-0 self-stretch" card={card()} line={lineOf(card(), true)} />
                            <Show when={card().source_quote}>
                              {(quote) => <SourceQuote>{plain(quote())}</SourceQuote>}
                            </Show>
                            <ActionProblems card={card()} error={decisions.error(card().id)} />
                            <div class="flex gap-1">
                              <DecisionButtons card={card()} onDecide={(type) => void decide(card(), type)} />
                            </div>
                          </div>
                        </AccordionPanel>
                      </AccordionItem>
                    </Show>
                  )}
                </For>
              </Accordion>
            </section>
          )}
        </For>
      </div>
      <p class="sr-only" role="status">
        {decisions.said()}
      </p>
    </section>
  );
}
