import { Button } from "@ui-sdk/solid/button";
import { createEffect, createSignal, For, Show } from "solid-js";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import { listActionCards } from "../ipc";
import { t } from "../i18n";
import { ActionList } from "./ActionCards";

interface ActionsQueueProps {
  /** The meetings with a card waiting, newest first. */
  meetings: { id: string; title: string }[];
  /** Changes when the daemon says a card moved: the cards are read again. */
  tick: number;
  onOpen: (id: string) => void;
}

/** Every card waiting for a decision, grouped under the meeting it came from. */
export function ActionsQueue(props: ActionsQueueProps) {
  const [cards, setCards] = createSignal<ActionCardDto[]>([]);

  createEffect(
    () => ({ ids: props.meetings.map((meeting) => meeting.id), tick: props.tick }),
    ({ ids }) => {
      void Promise.all(ids.map(listActionCards)).then(
        (lists) => setCards(lists.flat()),
        () => undefined,
      );
    },
  );

  const upsert = (card: ActionCardDto) =>
    setCards((current) => current.map((existing) => (existing.id === card.id ? card : existing)));
  const waiting = (id: string) => cards().filter((card) => card.meeting_id === id && card.state === "pending_review");

  return (
    <section class="actions queue" aria-label={t().actions.queueTitle}>
      <h1>{t().actions.queueTitle}</h1>
      <For each={props.meetings} fallback={<p class="empty">{t().actions.queueNone}</p>}>
        {(meeting) => (
          <Show when={waiting(meeting.id).length > 0}>
            <div class="queue-group">
              <div class="queue-head">
                <h2>{meeting.title}</h2>
                <Button data-size="sm" onClick={() => props.onOpen(meeting.id)}>
                  {t().actions.openMeeting}
                </Button>
              </div>
              <ActionList cards={waiting(meeting.id)} onCard={upsert} />
            </div>
          </Show>
        )}
      </For>
    </section>
  );
}
