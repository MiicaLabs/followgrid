import { Toast, ToastAction, ToastClose, ToastDescription, ToastRegion, ToastTitle } from "@ui-sdk/solid/toast";
import { Show } from "solid-js";
import { t } from "../i18n";
import { Icon, type IconName } from "./Icon";

/** The icon of a toast follows its id: one id per kind of confirmation. */
const ICONS: Record<string, IconName> = { export: "download", deleted: "trash-2" };

/** The main window's toasts: dark, bottom centre, with an icon, a detail, an optional action and a close button. */
export function AppToasts() {
  return (
    <ToastRegion class="toasts" align="center">
      {(toast) => (
        <Toast>
          <Icon name={ICONS[toast.id] ?? "check"} />
          <span class="toast-text">
            <ToastTitle />
            <ToastDescription />
          </span>
          <Show when={toast.action}>
            <ToastAction />
          </Show>
          <ToastClose class="toast-close" aria-label={t().meeting.closeToast}>
            <Icon name="x" size={14} />
          </ToastClose>
        </Toast>
      )}
    </ToastRegion>
  );
}
