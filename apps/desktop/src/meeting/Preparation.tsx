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
  const transcribing = () => props.preparation.stage === "transcribing";
  const transcribed = () => {
    if (!transcribing()) return t().preparation.done;
    const time = timeLeft(props.preparation);
    const left = time && (time.kind === "almost" ? t().preparation.almost : t().preparation.left(durationLabel(time.ms)));
    return [`${transcribedPercent(props.preparation)} %`, left].filter(Boolean).join(", ");
  };
  const details = () => ({
    transcription: transcribed(),
    summary: summaryDetail(props.settings),
    indexing: t().preparation.semantic,
  });
  const meanwhile = () => {
    if (!transcribing()) return t().preparation.readable;
    if (!props.settings) return "";
    return sent(props.settings).audio
      ? t().preparation.yourNotesCloud(providerLabel(props.settings.stt_base_url) ?? t().repair.theProvider)
      : t().preparation.yourNotes;
  };
  return (
    <section class={`${CARD} flex flex-col gap-4.5`} aria-label={t().preparation.title}>
      <h2 class="text-heading">{t().preparation.title}</h2>
      <p class="sr-only" role="status">
        {preparationLabel(props.preparation)}
      </p>
      <ol class="m-0 grid list-none grid-cols-3 gap-3 p-0">
        <For each={steps(props.preparation)}>
          {(step) => (
            <li class="flex min-w-0 flex-col gap-2">
              <span class="h-1.5 overflow-hidden rounded-pill bg-fill-lane" aria-hidden="true">
                <span class="block h-full rounded-pill bg-text-primary" style={{ width: `${step.fill * 100}%` }} />
              </span>
              <span class="text-control">{t().preparation.steps[step.id]}</span>
              <span class="text-meta text-text-muted tabular-nums">{details()[step.id]}</span>
            </li>
          )}
        </For>
      </ol>
      <Show when={meanwhile()}>{(text) => <p class="text-meta text-text-muted">{text()}</p>}</Show>
    </section>
  );
}
