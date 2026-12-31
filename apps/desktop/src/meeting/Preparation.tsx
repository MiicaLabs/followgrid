import { For, Show } from "solid-js";
import type { AiSettingsDto, PreparationDto } from "@followgrid/protocol-ts";
import { CARD } from "../components/card";
import { durationLabel, preparationLabel } from "../rules/format";
import { t } from "../i18n";
import { sent } from "../rules/privacy";
import { steps, timeLeft, transcribedPercent } from "../rules/preparation";
import { providerLabel } from "../main/providers";

const languageLabel = (code: string) => {
  const languages = t().preparation.languages;
  return code === "fr" ? languages.fr : code === "en" ? languages.en : languages.auto;
};

/** "Google Gemini · en français": who writes the summary and in which language, or why nobody will. */
export function summaryDetail(settings: AiSettingsDto | null): string {
  if (!settings) return "";
  if (settings.summary_engine !== "cloud") return t().preparation.summaryOff;
  return [providerLabel(settings.base_url), languageLabel(settings.summary_language)].filter(Boolean).join(" · ");
}

/** While the call is prepared: the three steps, each with its bar, and what stays possible meanwhile. */
export function PreparationCard(props: { preparation: PreparationDto; settings: AiSettingsDto | null }) {
  const left = () => {
    const time = timeLeft(props.preparation);
    if (!time) return "";
    return time.kind === "almost" ? t().preparation.almost : t().preparation.left(durationLabel(time.ms));
  };
  return (
    <section class={`${CARD} prep-card`} aria-label={t().preparation.title}>
      <h2 class="text-heading">{t().preparation.title}</h2>
      <p class="sr-only" role="status">
        {preparationLabel(props.preparation)}
      </p>
      <ol class="prep-steps">
        <For each={steps(props.preparation)}>
          {(step) => (
            <li class="prep-step" data-state={step.state}>
              <span class="step-bar" aria-hidden="true">
                <span style={{ width: `${Math.max(0.6, step.fill * 100)}%` }} />
              </span>
              <span class="prep-line">
                <span class="prep-name">{t().preparation.steps[step.id]}</span>
                <Show when={step.id === "transcription" && step.state === "running"}>
                  <span class="prep-percent">{transcribedPercent(props.preparation)} %</span>
                </Show>
              </span>
              <span class="prep-detail">
                {step.id === "transcription"
                  ? left()
                  : step.id === "summary"
                    ? summaryDetail(props.settings)
                    : t().preparation.semantic}
              </span>
            </li>
          )}
        </For>
      </ol>
      {/* While the summary is written there is nothing to add: the notes below say they are never rewritten. */}
      <Show when={props.preparation.stage === "transcribing" && props.settings}>
        {(settings) => (
          <p class="text-meta text-text-secondary">
            {sent(settings()).audio
              ? t().preparation.yourNotesCloud(providerLabel(settings().stt_base_url) ?? t().repair.theProvider)
              : t().preparation.yourNotes}
          </p>
        )}
      </Show>
    </section>
  );
}
