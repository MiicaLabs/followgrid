import type { ActionCardDto } from "@followgrid/protocol-ts";
import { ActionCards } from "./ActionCards";
import { NoteEditor } from "./NoteEditor";

interface MeetingDetailProps {
  meetingId: string;
  cards: ActionCardDto[];
  onCard: (card: ActionCardDto) => void;
}

export function MeetingDetail(props: MeetingDetailProps) {
  return (
    <article class="meeting-detail">
      <h1>{props.meetingId}</h1>
      <NoteEditor meetingId={props.meetingId} />
      <ActionCards cards={props.cards} onCard={props.onCard} />
    </article>
  );
}
