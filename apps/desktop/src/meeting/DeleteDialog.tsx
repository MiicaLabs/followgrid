import {
  AlertDialog,
  AlertDialogBackdrop,
  AlertDialogClose,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogTitle,
} from "@ui-sdk/solid/alert-dialog";
import { Show } from "solid-js";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import { durationLabel } from "../rules/format";
import { t } from "../i18n";
import { kindOf } from "../actions/actionView";

interface DeleteDialogProps {
  open: boolean;
  onClose: () => void;
  /** Resolves once the meeting is gone; a rejection keeps the dialog open. */
  onDelete: () => Promise<void>;
  title: string;
  /** 0 while the meeting has no end. */
  durationMs: number;
  notes: number;
  cards: ActionCardDto[];
}

/** Asks before a meeting is deleted, saying what goes and what stays in the other tools. */
export function DeleteDialog(props: DeleteDialogProps) {
  // Executed actions already live in their tools: deleting the meeting does not undo them.
  const executed = () => [
    ...new Set(props.cards.filter((card) => card.state === "executed").map((card) => t().actions.kinds[kindOf(card.kind).id])),
  ];
  return (
    <AlertDialog open={props.open} onOpenChange={(open) => !open && props.onClose()}>
      <AlertDialogBackdrop />
      <AlertDialogContent class="delete-dialog" initialFocus="[data-autofocus]">
        <AlertDialogTitle>{t().meeting.deleteTitle}</AlertDialogTitle>
        <AlertDialogDescription>{t().meeting.deleteDescription(props.title)}</AlertDialogDescription>
        <ul class="delete-list">
          <li>
            {props.durationMs > 0
              ? t().meeting.deleteAudioFor(durationLabel(props.durationMs))
              : t().meeting.deleteAudio}
          </li>
          <li>
            {t().meeting.deleteTranscript}
          </li>
          <li>
            {t().meeting.deleteNotes(props.notes)}
          </li>
        </ul>
        <Show when={executed().length > 0}>
          <p class="hint">{t().meeting.deleteActionsStay(executed().join(", "))}</p>
        </Show>
        <div class="dialog-buttons">
          <AlertDialogClose data-autofocus="">{t().meeting.cancel}</AlertDialogClose>
          <AlertDialogClose data-variant="destructive" action={() => props.onDelete()}>
            {t().meeting.deleteConfirm}
          </AlertDialogClose>
        </div>
      </AlertDialogContent>
    </AlertDialog>
  );
}
