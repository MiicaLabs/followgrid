import { Accordion, AccordionPanel, AccordionHeader, AccordionItem, AccordionTrigger } from "@ui-sdk/solid/accordion";
import { Button } from "@ui-sdk/solid/button";
import { createEffect, createSignal, For, Show } from "solid-js";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import { ActionProblems, actionLine } from "../components/ActionCardView";
import { Notice } from "../components/Notice";
import { stateWords } from "../components/StatePill";
import { errorMessage, listActionCards } from "../ipc";
import { t } from "../i18n";
import { createDecisions, DecisionButtons, focusAfter } from "./ActionCards";
import { keepPlace, kindOf, nextWaiting, previewOf, queueRows } from "./actionView";
import { createScrolledPast } from "./scrolledPast";

interface QueueMeeting {
  id: string;
  title: string;
}

interface ActionsQueueProps {
  /** The meetings with a card waiting, newest first. */
  meetings: QueueMeeting[];
  /** Changes when the daemon says a card moved: the cards are read again. */
  tick: number;
  onOpen: (id: string) => void;
}

const kindName = (card: ActionCardDto) => t().actions.kinds[kindOf(card.kind).id];

/** The whole text of an open row, without repeating what its title already says. */
function RowText(props: { card: ActionCardDto }) {
  const preview = () => previewOf(props.card.payload_json);
  const line = () => actionLine(props.card);
  const subject = () => preview().heading ?? props.card.title;
  return (
    <div class="review-text">
      <Show when={preview().destination}>
        {(destination) => (
          <Show when={!line().includes(destination())}>
            <p class="action-target">{destination()}</p>
          </Show>
        )}
      </Show>
      <Show when={subject() !== line()}>
        <strong>{subject()}</strong>
      </Show>
      <Show when={preview().excerpt}>{(excerpt) => <p>{excerpt()}</p>}</Show>
      <Show when={preview().raw}>{(raw) => <pre class="action-card-payload">{raw()}</pre>}</Show>
    </div>
  );
}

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
  let top!: HTMLDivElement;
  const scrolled = createScrolledPast(() => top);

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
    () => ({ waiting: props.meetings.map(({ id, title }) => ({ id, title })), tick: props.tick }),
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
    <section class="review" aria-labelledby="review-title" ref={(element) => (root = element)}>
      <div class="settings-top" ref={(element) => (top = element)} />
      {/* The header covers the window's drag strip, so it drags the window itself. */}
      <div class="settings-head" data-scrolled={scrolled() ? "" : undefined} data-tauri-drag-region>
        <div class="settings-column" data-tauri-drag-region>
          <h1 id="review-title" tabindex="-1" data-tauri-drag-region>
            {t().actions.queueTitle}
          </h1>
          <Show when={inOrder().length > 0}>
            <p class="hint">{t().actions.hint}</p>
          </Show>
        </div>
      </div>
      <div class="settings-column review-list">
        <Show when={readError()}>
          {(message) => (
            <div class="review-unread">
              <Notice role="alert" details={message()}>
                {t().actions.notRead}
              </Notice>
              <Button onClick={() => void load(known)}>{t().actions.retry}</Button>
            </div>
          )}
        </Show>
        <Show when={read() && !readError() && inOrder().length === 0}>
          <p class="empty">{t().actions.queueNone}</p>
        </Show>
        <For each={meetings().filter((meeting) => cardsOf(meeting.id).length > 0)} keyed={(meeting) => meeting.id}>
          {(meeting) => (
            <section class="surface review-meeting" aria-labelledby={`review-${meeting().id}`}>
              <div class="review-meeting-head">
                <h2 id={`review-${meeting().id}`}>{meeting().title}</h2>
                <Button data-size="sm" onClick={() => props.onOpen(meeting().id)}>
                  {t().actions.openMeeting}
                </Button>
              </div>
              <Accordion
                collapsible
                value={open() === null ? [] : [open()!]}
                onValueChange={(value) => setPicked(value[0] ?? null)}
              >
                <For each={cardsOf(meeting().id)} keyed={(card) => card.id}>
                  {(card) => (
                    <Show
                      when={card().state === "pending_review"}
                      fallback={
                        <div class="review-row" data-card={card().id}>
                          <div class="review-receipt">
                            <span class="review-name">
                              <strong>{kindName(card())}</strong>
                              <span class="action-target">{actionLine(card())}</span>
                              <span class="review-state">{stateWords(card().state, decisions.at(card().id))}</span>
                            </span>
                          </div>
                        </div>
                      }
                    >
                      <AccordionItem class="review-row" value={card().id} data-card={card().id}>
                        <AccordionHeader>
                          <AccordionTrigger>
                            <span class="review-name">
                              <strong>{kindName(card())}</strong>
                              <span class="action-target">{actionLine(card())}</span>
                            </span>
                          </AccordionTrigger>
                        </AccordionHeader>
                        <AccordionPanel>
                          <div class="review-body">
                            <RowText card={card()} />
                            <Show when={card().source_quote}>
                              {(quote) => <blockquote class="action-card-quote">{quote()}</blockquote>}
                            </Show>
                            <ActionProblems card={card()} error={decisions.error(card().id)} />
                            <div class="action-card-buttons">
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
