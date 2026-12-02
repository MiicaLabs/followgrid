import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { Show } from "solid-js";
import type { MeetingStatusDto } from "@followgrid/protocol-ts";

interface EmptyStateProps {
  what: "summary" | "transcript";
  /** `null` when the meeting is not in the recent list. */
  status: MeetingStatusDto | null;
  onOpenSettings: () => void;
}

function reason(what: EmptyStateProps["what"], status: MeetingStatusDto | null): string {
  const text = t().empty[what];
  if (status === "recording") return text.recording;
  if (status === "processing") return text.processing;
  if (status === "failed") return text.failed;
  return text.none;
}

/** Says why a part of the meeting is empty, with a way to fix it when a model could be the cause. */
export function EmptyState(props: EmptyStateProps) {
  const fixable = () => props.status === null || props.status === "ready";
  return (
    <div class="empty-state">
      <p class="empty">{reason(props.what, props.status)}</p>
      <Show when={fixable()}>
        <Button data-variant="ghost" onClick={props.onOpenSettings}>
          {t().empty.openSettings}
        </Button>
      </Show>
    </div>
  );
}
