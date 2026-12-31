import { Show } from "solid-js";
import type { AiSettingsDto, MeetingDto } from "@followgrid/protocol-ts";
import { CARD } from "../components/card";
import { Button } from "../components/Button";
import { Icon } from "../components/Icon";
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
  const length = () => {
    const ms = meetingLength(props.meeting);
    return ms === null ? "" : durationLabel(ms);
  };
  return (
    <section class={`${CARD} untranscribed`} aria-label={t().repair.untranscribedTitle}>
      <h2 class="text-heading">{t().repair.untranscribedTitle}</h2>
      <p>
        {t().repair.audioKept(length())}
        <Show when={props.meeting.transcript_state === "failed"}> {t().repair.lastFailed}</Show>
      </p>
      <div class="repair-actions">
        <Button variant="solid" onClick={props.onTranscribe}>
          {t().repair.transcribeNow}
        </Button>
        <Button onClick={props.onListen}>
          {t().repair.listenFirst}
        </Button>
        <Show when={props.meeting.transcript_state === "unavailable"}>
          <Button variant="ghost" onClick={props.onOpenSettings}>
            {t().repair.transcriptionSettings}
          </Button>
        </Show>
      </div>
      <Show when={props.meeting.voices_mixed}>
        <p class="mono-note">
          {t().repair.mono}
        </p>
      </Show>
    </section>
  );
}

/** A summary that failed: why, that the rest is safe, and the two ways out. */
export function SummaryFailed(props: {
  meeting: MeetingDto;
  settings: AiSettingsDto | null;
  onRegenerate: () => void;
  onChangeProvider: () => void;
}) {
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
    <>
      <div class={`${CARD} failure-banner`} role="alert">
        <Icon name="circle-alert" size={14} />
        <div>
          <p class="failure-title">{t().repair.summaryFailedTitle}</p>
          <p class="failure-detail">{reason()}</p>
        </div>
      </div>
      <div class="repair-actions">
        <Button variant="solid" onClick={props.onRegenerate}>
          {t().repair.regenerate}
        </Button>
        <Button onClick={props.onChangeProvider}>
          {t().repair.changeProvider}
        </Button>
      </div>
    </>
  );
}
