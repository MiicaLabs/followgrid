import { Show } from "solid-js";
import type { AiSettingsDto, MeetingDto } from "@followgrid/protocol-ts";
import { Button } from "../components/Button";
import { StateCard } from "../components/StateCard";
import { durationLabel, meetingLength } from "../rules/format";
import { t } from "../i18n";
import { providerLabel } from "../main/providers";

/** A recording whose transcript is missing: the audio is still here, and one click transcribes it. */
export function UntranscribedCard(props: {
  meeting: MeetingDto;
  onTranscribe: () => void;
  onListen: () => void;
  onOpenSettings: () => void;
}) {
  const text = () => {
    const ms = meetingLength(props.meeting);
    return [
      t().repair.audioKept(ms === null ? "" : durationLabel(ms)),
      props.meeting.transcript_state === "failed" && t().repair.lastFailed,
      props.meeting.voices_mixed && t().repair.mono,
    ]
      .filter(Boolean)
      .join(" ");
  };
  return (
    <StateCard title={t().repair.untranscribedTitle} text={text()}>
      <Button variant="solid" onClick={props.onTranscribe}>
        {t().repair.transcribeNow}
      </Button>
      <Button onClick={props.onListen}>{t().repair.listenFirst}</Button>
      <Show when={props.meeting.transcript_state === "unavailable"}>
        <Button variant="ghost" onClick={props.onOpenSettings}>
          {t().repair.transcriptionSettings}
        </Button>
      </Show>
    </StateCard>
  );
}

/** A summary that failed: why, that the rest is safe, and the two ways out. */
export function SummaryFailed(props: {
  meeting: MeetingDto;
  settings: AiSettingsDto | null;
  onRegenerate: () => void;
  onOpenSettings: () => void;
}) {
  const refused = () => props.meeting.summary_failure === "credentials";
  const title = () =>
    props.meeting.summary_failure === "rate_limit" ? t().repair.summaryDelayedTitle : t().repair.summaryFailedTitle;
  const reason = () => {
    const provider = providerLabel(props.settings?.base_url ?? null) ?? t().repair.theProvider;
    const failure = t().repair.failure;
    switch (props.meeting.summary_failure) {
      case "timeout":
        return failure.timeout(provider);
      case "credentials":
        return failure.credentials(provider);
      case "rate_limit":
        return failure.rateLimit(provider);
      default:
        return failure.other(provider);
    }
  };
  return (
    <StateCard title={title()} text={reason()} role="alert">
      {/* The same key would be refused again: it comes first. */}
      <Show when={refused()}>
        <Button variant="solid" onClick={props.onOpenSettings}>
          {t().repair.checkKey}
        </Button>
      </Show>
      <Button variant={refused() ? "outline" : "solid"} onClick={props.onRegenerate}>
        {t().repair.regenerate}
      </Button>
      <Show when={!refused()}>
        <Button onClick={props.onOpenSettings}>{t().repair.changeProvider}</Button>
      </Show>
    </StateCard>
  );
}
