import { Button } from "../components/Button";
import { StateCard } from "../components/StateCard";
import { t } from "../i18n";
import { Match, Show, Switch } from "solid-js";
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
  onDelete: () => void;
}

/** Why a part is missing, from what was recorded for this meeting. */
function reason(what: EmptyStateProps["what"], meeting: MeetingDto | null, material: boolean): string {
  if (meeting === null) return t().empty[what].none;
  if (meeting.status === "recording") return t().empty[what].recording;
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
      return material ? summary.empty : summary.nothingHeard;
    case "unavailable":
      return summary.unavailable;
    case "done":
      return summary.none;
  }
}

/** Says why a part of the meeting is empty, with the way out when there is one. */
export function EmptyState(props: EmptyStateProps) {
  const material = () => props.material !== false;
  const text = () => reason(props.what, props.meeting, material());
  const ready = () => props.meeting?.status === "ready";
  const summary = () => (ready() && props.what === "summary" ? props.meeting!.summary_state : null);
  // Notes written since may give an empty summary something to say.
  const writable = () => material() && (summary() === "empty" || summary() === "unavailable");
  return (
    <Switch fallback={<p class="text-text-muted">{text()}</p>}>
      <Match when={props.meeting?.status === "failed"}>
        <StateCard title={t().empty.interrupted.title} text={t().empty.interrupted.text}>
          <Button onClick={props.onDelete}>{t().meeting.delete}</Button>
        </StateCard>
      </Match>
      <Match when={ready() && props.what === "transcript" && props.meeting?.transcript_state === "done"}>
        <StateCard title={t().empty.transcript.noSpeechTitle} text={text()}>
          <Button variant="solid" onClick={() => props.onOpenSettings("permissions")}>
            {t().empty.testSound}
          </Button>
        </StateCard>
      </Match>
      <Match when={summary() !== null && summary() !== "pending"}>
        <StateCard title={t().empty.summary.title} text={text()}>
          <Show when={summary() === "unavailable"}>
            {/* With no provider, trying again cannot work: the settings come first. */}
            <Button variant="solid" onClick={() => props.onOpenSettings()}>
              {t().empty.chooseProvider}
            </Button>
          </Show>
          <Show when={writable()}>
            <Button variant={summary() === "empty" ? "solid" : "outline"} onClick={props.onRetry}>
              {t().empty.summarize}
            </Button>
          </Show>
        </StateCard>
      </Match>
    </Switch>
  );
}
