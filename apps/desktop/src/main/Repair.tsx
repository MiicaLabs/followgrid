import { Button } from "@ui-sdk/solid/button";
import { Show } from "solid-js";
import type { AiSettingsDto, MeetingDto } from "@followgrid/protocol-ts";
import { Icon } from "../components/Icon";
import { durationLabel } from "../format";
import { t } from "../i18n";
import { providerLabel } from "./providers";

/** A recording whose transcript is missing: the audio is still here, and one click transcribes it. */
export function UntranscribedCard(props: {
  meeting: MeetingDto;
  onTranscribe: () => void;
  onListen: () => void;
  onOpenSettings: () => void;
}) {
  const length = () =>
    props.meeting.ended_at_ms !== null ? durationLabel(props.meeting.ended_at_ms - props.meeting.started_at_ms) : "";
  return (
    <section class="untranscribed" aria-label={t().repair.untranscribedTitle}>
      <span class="untranscribed-icon">
        <Icon name="audio-lines" size={20} />
      </span>
      <h2>{t().repair.untranscribedTitle}</h2>
      <p>
        {t().repair.audioKept(length())}
        <Show when={props.meeting.transcript_state === "failed"}> {t().repair.lastFailed}</Show>
      </p>
      <div class="repair-actions">
        <Button data-variant="solid" onClick={props.onTranscribe}>
          <Icon name="audio-lines" />
          {t().repair.transcribeNow}
        </Button>
        <Button onClick={props.onListen}>
          <Icon name="play" />
          {t().repair.listenFirst}
        </Button>
        <Show when={props.meeting.transcript_state === "unavailable"}>
          <Button data-variant="ghost" onClick={props.onOpenSettings}>
            {t().repair.transcriptionSettings}
          </Button>
        </Show>
      </div>
      <Show when={props.meeting.voices_mixed}>
        <p class="mono-note">
          <Icon name="info" size={14} />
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
      <div class="banner failure-banner" role="alert">
        <Icon name="circle-alert" />
        <div>
          <p class="failure-title">{t().repair.summaryFailedTitle}</p>
          <p class="failure-detail">{reason()}</p>
        </div>
      </div>
      <div class="repair-actions">
        <Button data-variant="solid" onClick={props.onRegenerate}>
          <Icon name="refresh-cw" />
          {t().repair.regenerate}
        </Button>
        <Button onClick={props.onChangeProvider}>
          <Icon name="plus" />
          {t().repair.changeProvider}
        </Button>
      </div>
    </>
  );
}
