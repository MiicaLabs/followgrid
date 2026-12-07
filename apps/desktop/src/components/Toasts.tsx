import { Toast, ToastAction, ToastClose, ToastDescription, ToastRegion, ToastTitle, toast } from "@ui-sdk/solid/toast";
import { Show } from "solid-js";
import { t } from "../i18n";
import type { Problem } from "../main/errorView";
import { Icon, type IconName } from "./Icon";

/** The icon of a confirmation follows its id; a problem's follows its tone. */
const ICONS: Record<string, IconName> = { export: "download", deleted: "trash-2", error: "circle-alert", warning: "triangle-alert" };

/** A problem as a toast: what happened, what to do, an optional way there and the raw message folded away. */
export function showProblem(problem: Problem, onAction?: () => void) {
  const words = t().problems[problem.id];
  toast({
    // One toast per kind of problem: a repeat updates it instead of stacking.
    id: `problem-${problem.id}`,
    type: problem.tone,
    title: words.title,
    description: (
      <>
        <span>{words.text}</span>
        <Show when={problem.details}>
          {(details) => (
            <details class="toast-details">
              <summary>{t().problems.details}</summary>
              <code>{details()}</code>
            </details>
          )}
        </Show>
      </>
    ),
    duration: 8000,
    action:
      problem.action === "ai-settings" && onAction ? { label: t().problems.openAiSettings, onAction } : undefined,
  });
}

/** The main window's toasts: dark, bottom centre, with an icon, a detail, an optional action and a close button. */
export function AppToasts() {
  return (
    <ToastRegion class="toasts" align="center">
      {(toast) => (
        <Toast>
          <Icon name={ICONS[toast.id] ?? ICONS[toast.type] ?? "check"} />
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
