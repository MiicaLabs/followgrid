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
  if (status === "recording") return `The ${what} appears after the call.`;
  if (status === "processing") return `The ${what} is still being processed.`;
  if (status === "failed") return `The recording did not finish, so there is no ${what}.`;
  return what === "summary"
    ? "No summary was generated. A summary needs an AI model: set one up in Settings."
    : "No transcript. Either nothing was said, or no speech model is set up.";
}

/** Says why a part of the meeting is empty, with a way to fix it when a model could be the cause. */
export function EmptyState(props: EmptyStateProps) {
  const fixable = () => props.status === null || props.status === "ready";
  return (
    <div class="empty-state">
      <p class="empty">{reason(props.what, props.status)}</p>
      <Show when={fixable()}>
        <Button data-variant="ghost" onClick={props.onOpenSettings}>
          Open Settings
        </Button>
      </Show>
    </div>
  );
}
