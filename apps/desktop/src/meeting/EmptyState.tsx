import { Button } from "../components/Button";
import { EmptyPage } from "../components/EmptyPage";
import { t } from "../i18n";
import { Show } from "solid-js";
import type { MeetingDto } from "@followgrid/protocol-ts";
import type { SettingsTab } from "../settings/Settings";

interface EmptyStateProps {
  what: "summary" | "transcript";
  /** Summary only: `false` when there is no transcript and no note to write it from. */
  material?: boolean;
  /** `null` when the meeting is not in the recent list. */
  meeting: MeetingDto | null;
  onOpenSettings: (tab?: SettingsTab) => void;
  /** Transcribes or summarizes the meeting again. */
  onRetry: () => void;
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
  const state = () => (props.what === "transcript" ? props.meeting?.transcript_state : props.meeting?.summary_state);
  const fixable = () =>
    props.meeting?.status === "ready" && (state() === "failed" || state() === "unavailable");
  const barren = () => props.what === "summary" && props.material === false;
  // Notes written since may give an empty summary something to say.
  const retryable = () =>
    !barren() && (fixable() || (props.what === "summary" && props.meeting?.status === "ready" && state() === "empty"));
  // With no provider, trying again cannot work: the settings come first.
  const needsProvider = () => fixable() && state() === "unavailable";
  const settings = () => (
    <Show when={fixable()}>
      <Button variant={needsProvider() ? undefined : "ghost"} onClick={() => props.onOpenSettings()}>
        {t().empty.openSettings}
      </Button>
    </Show>
  );
  const silent = () => props.what === "transcript" && props.meeting?.status === "ready" && state() === "done";
  return (
    <Show
      when={!silent()}
      fallback={
        <EmptyPage art="speech" title={t().empty.transcript.noSpeechTitle} text={t().empty.transcript.noSpeech}>
          <Button onClick={() => props.onOpenSettings("permissions")}>{t().empty.openSettings}</Button>
        </EmptyPage>
      }
    >
      <div class="empty-state">
        <p class="text-text-secondary">
          {barren() && state() === "empty" && props.meeting?.status === "ready"
            ? t().empty.summary.nothingHeard
            : reason(props.what, props.meeting)}
        </p>
        <div class="empty-actions">
          <Show when={needsProvider()}>{settings()}</Show>
          <Show when={retryable()}>
            <Button variant={needsProvider() ? "ghost" : undefined} onClick={props.onRetry}>
              {props.what === "transcript" ? t().empty.transcribe : t().empty.summarize}
            </Button>
          </Show>
          <Show when={!needsProvider()}>{settings()}</Show>
        </div>
      </div>
    </Show>
  );
}
