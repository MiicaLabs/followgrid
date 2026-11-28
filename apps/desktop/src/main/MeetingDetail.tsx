import { Button } from "@ui-sdk/solid/button";
import { confirm } from "@ui-sdk/solid/alert-dialog";
import { createSignal, Show } from "solid-js";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import { deleteMeeting, errorMessage } from "../ipc";
import { ActionCards } from "./ActionCards";
import { NoteEditor } from "./NoteEditor";

interface MeetingDetailProps {
  meetingId: string;
  title: string;
  cards: ActionCardDto[];
  onCard: (card: ActionCardDto) => void;
  onDeleted: (meetingId: string) => void;
}

export function MeetingDetail(props: MeetingDetailProps) {
  const [error, setError] = createSignal<string | null>(null);

  const remove = async () => {
    const yes = await confirm({
      title: "Delete this meeting?",
      description: "Its transcript, notes, actions and audio are erased from this device. This cannot be undone.",
      confirmLabel: "Delete",
    });
    if (!yes) return;
    try {
      await deleteMeeting(props.meetingId);
      props.onDeleted(props.meetingId);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  return (
    <article class="meeting-detail">
      <header class="meeting-head">
        <h1>{props.title}</h1>
        <Button data-variant="destructive" onClick={remove}>
          Delete meeting
        </Button>
      </header>
      <Show when={error()}>
        {(message) => (
          <p class="notice" role="alert">
            {message()}
          </p>
        )}
      </Show>
      <NoteEditor meetingId={props.meetingId} />
      <ActionCards cards={props.cards} onCard={props.onCard} />
    </article>
  );
}
