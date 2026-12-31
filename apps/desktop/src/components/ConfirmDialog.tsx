import {
  AlertDialog,
  AlertDialogBackdrop,
  AlertDialogClose,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogTitle,
} from "@ui-sdk/solid/alert-dialog";
import type { JSX } from "@solidjs/web";
import { t } from "../i18n";
import { buttonClass } from "./Button";
import { DIALOG, DIALOG_TITLE } from "./dialog";

/** Asks before something is deleted. The keyboard starts on "Annuler"; a promise from `onConfirm` keeps it open. */
export function ConfirmDialog(props: {
  open: boolean;
  title: string;
  description: string;
  confirmLabel: string;
  /** Red, for a meeting: it cannot be had again. */
  destructive?: boolean;
  onClose: () => void;
  onConfirm: () => unknown;
  /** What goes and what stays, between the question and the buttons. */
  children?: JSX.Element;
}) {
  return (
    <AlertDialog open={props.open} onOpenChange={(open) => !open && props.onClose()}>
      <AlertDialogBackdrop />
      <AlertDialogContent class={`${DIALOG} w-[min(460px,calc(100vw-48px))] gap-4 p-7`}>
        <AlertDialogTitle class={DIALOG_TITLE}>{props.title}</AlertDialogTitle>
        <AlertDialogDescription class="-mt-2 text-base text-text-primary">{props.description}</AlertDialogDescription>
        {props.children}
        <div class="mt-1 flex justify-end gap-3">
          <AlertDialogClose class={buttonClass()}>{t().meeting.cancel}</AlertDialogClose>
          <AlertDialogClose
            class={buttonClass({ variant: props.destructive ? "destructive" : "solid" })}
            action={() => props.onConfirm()}
          >
            {props.confirmLabel}
          </AlertDialogClose>
        </div>
      </AlertDialogContent>
    </AlertDialog>
  );
}
