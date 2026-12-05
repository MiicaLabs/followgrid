import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { Show } from "solid-js";
import type { MeetingDto } from "@followgrid/protocol-ts";

interface EmptyStateProps {
  what: "summary" | "transcript";
  /** `null` when the meeting is not in the recent list. */
  meeting: MeetingDto | null;
  onOpenSettings: () => void;
}

/** Why a part is missing, from what was recorded for this meeting. */
function reason(what: EmptyStateProps["what"], meeting: MeetingDto | null): string {
  const text = t().empty[what];
  if (meeting === null) return text.none;
  if (meeting.status === "recording") return text.recording;
  if (meeting.status === "failed") return text.interrupted;
  if (what === "transcript") {
    const transcript = t().empty.transcript;
    switch (meeting.transcript_state) {
      case "pending":
        return transcript.processing;
      case "failed":
        return transcript.failed;
      case "unavailable":
        return transcript.unavailable;
      case "done":
        return transcript.noSpeech;
    }
  }
  const summary = t().empty.summary;
  switch (meeting.summary_state) {
    case "pending":
      return meeting.preparation?.stage === "summarizing" ? summary.writing : summary.processing;
    case "failed":
      return summary.failed;
    case "empty":
      return summary.empty;
    case "unavailable":
      return summary.unavailable;
    case "done":
      return summary.none;
  }
}

/** Says why a part of the meeting is empty, with a way to fix it when settings could be the cause. */
export function EmptyState(props: EmptyStateProps) {
  const fixable = () => {
    const state = props.what === "transcript" ? props.meeting?.transcript_state : props.meeting?.summary_state;
    return props.meeting?.status === "ready" && (state === "failed" || state === "unavailable");
  };
  return (
    <div class="empty-state">
      <p class="empty">{reason(props.what, props.meeting)}</p>
      <Show when={fixable()}>
        <Button data-variant="ghost" onClick={props.onOpenSettings}>
          {t().empty.openSettings}
        </Button>
      </Show>
    </div>
  );
}
