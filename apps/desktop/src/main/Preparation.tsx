import { For, Show } from "solid-js";
import type { AiSettingsDto, PreparationDto } from "@followgrid/protocol-ts";
import { Icon } from "../components/Icon";
import { durationLabel, preparationLabel } from "../format";
import { t } from "../i18n";
import { sent } from "./privacy";
import { steps, timeLeft, transcribedPercent, type StepState } from "./preparationView";
import { providerLabel } from "./providers";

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

function StepIcon(props: { state: StepState }) {
  return (
    <Show when={props.state !== "waiting"} fallback={<span class="step-dot" aria-hidden="true" />}>
      <span class="step-icon" data-state={props.state}>
        <Icon name={props.state === "done" ? "check" : "loader-circle"} size={14} />
      </span>
    </Show>
  );
}

/** While the call is transcribed: the three steps, each with its bar, and what stays possible meanwhile. */
export function PreparationCard(props: { preparation: PreparationDto; settings: AiSettingsDto | null }) {
  const left = () => {
    const time = timeLeft(props.preparation);
    if (!time) return "";
    return time.kind === "almost" ? t().preparation.almost : t().preparation.left(durationLabel(time.ms));
  };
  return (
    <section class="prep-card" aria-label={t().preparation.title}>
      <h2>{t().preparation.title}</h2>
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
                <StepIcon state={step.state} />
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
      <Show when={props.settings}>
        {(settings) => (
          <p class="hint">
            {sent(settings()).audio
              ? t().preparation.yourNotesCloud(providerLabel(settings().base_url) ?? t().repair.theProvider)
              : t().preparation.yourNotes}
          </p>
        )}
      </Show>
    </section>
  );
}

/** While the summary is written: the steps as lines, then placeholders for the text to come. */
export function WritingSummary(props: { preparation: PreparationDto; settings: AiSettingsDto | null }) {
  const line = (id: "transcription" | "summary" | "indexing", state: StepState) => {
    const name = t().preparation.steps[id];
    if (state === "done") return `${name} · ${t().preparation.done}`;
    if (state === "waiting") return `${name} · ${t().preparation.waiting}`;
    if (id !== "summary") return `${name} · ${t().preparation.semantic}…`;
    const language = languageLabel(props.settings?.summary_language ?? "auto");
    return `${name} · ${t().preparation.writing(language, providerLabel(props.settings?.base_url ?? null))}`;
  };
  return (
    <>
      <ol class="writing-steps" aria-label={t().preparation.title}>
        <For each={steps(props.preparation)}>
          {(step) => (
            <li data-state={step.state}>
              <StepIcon state={step.state} />
              <span>{line(step.id, step.state)}</span>
            </li>
          )}
        </For>
      </ol>
      <div class="writing-skeleton" aria-hidden="true">
        <span style={{ width: "100%" }} />
        <span style={{ width: "85%" }} />
        <span style={{ width: "92%" }} />
        <span style={{ width: "39%" }} />
      </div>
      <p class="hint">{t().preparation.notesStay}</p>
    </>
  );
}

/** The follow-up rail before there is anything to show: what will come, as two placeholder cards. */
export function RailSkeleton() {
  return (
    <section class="actions rail-skeleton" aria-label={t().preparation.railTitle}>
      <h2>
        <Icon name="square-check" />
        {t().preparation.railTitle}
      </h2>
      <p class="hint">{t().preparation.railText}</p>
      <For each={[0, 1]}>
        {() => (
          <div class="skeleton-card" aria-hidden="true">
            <span class="skeleton-head">
              <span class="skeleton-square" />
              <span class="skeleton-lines">
                <span style={{ width: "120px" }} />
                <span style={{ width: "180px" }} />
              </span>
            </span>
            <span class="skeleton-block" />
          </div>
        )}
      </For>
    </section>
  );
}
