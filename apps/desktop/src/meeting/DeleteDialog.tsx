import { Show } from "solid-js";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import { durationLabel } from "../rules/format";
import { ConfirmDialog } from "../components/ConfirmDialog";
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
    <ConfirmDialog
      open={props.open}
      title={t().meeting.deleteTitle}
      description={t().meeting.deleteDescription(props.title)}
      confirmLabel={t().meeting.deleteConfirm}
      destructive
      onClose={props.onClose}
      onConfirm={props.onDelete}
    >
      <ul class="m-0 flex list-none flex-col gap-2 rounded-control bg-surface-sunken px-3.5 py-3 text-base text-text-secondary">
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
        <p class="text-meta text-text-secondary">{t().meeting.deleteActionsStay(executed().join(", "))}</p>
      </Show>
    </ConfirmDialog>
  );
}
