import { Radio, RadioGroup } from "@ui-sdk/solid/radio";
import { createSignal, For, onSettled, Show } from "solid-js";
import { Icon } from "../components/Icon";
import { NumberField } from "../components/NumberField";
import { t } from "../i18n";
import { errorMessage, getAudioSettings, setAudioSettings } from "../ipc";
import { type Failure, FieldError, HELP, Rows, Section, SettingRow, STATUS } from "./SettingRow";

type Mode = "keep" | "days" | "zero_audio";

const modes = (): { value: Mode; label: string; text: string }[] => [
  { value: "keep", label: t().retention.forever, text: t().retention.foreverText },
  { value: "days", label: t().retention.days, text: t().retention.daysText },
  { value: "zero_audio", label: t().retention.zeroAudio, text: t().retention.zeroAudioText },
];

const CHOICE =
  "flex h-auto w-auto cursor-default flex-col items-start justify-start gap-1.5 rounded-group border-0 bg-surface-canvas " +
  "px-4.5 py-4 text-start text-text-primary inset-ring inset-ring-border-hairline hover:bg-surface-sunken " +
  "data-checked:inset-ring-2 data-checked:inset-ring-text-primary " +
  // Clear of the edge: on it, the focus would pass for the choice.
  "focus-visible:outline-offset-2";

const DEFAULT_DAYS = 30;
// What the daemon accepts.
const MAX_DAYS = 3650;
const MAX_BUDGET_GB = 10_000;

type Retention = { mode: Mode; days: number; budget: number | null };

/** How long the audio is kept, and how much room it may take. Each change is saved at once. */
export function RetentionSettings() {
  const [saved, setSaved] = createSignal<Retention | null>(null);
  const [days, setDays] = createSignal<number | null>(DEFAULT_DAYS);
  const [budget, setBudget] = createSignal<number | null>(null);
  const [error, setError] = createSignal<Failure | null>(null);
  /** The number just saved: a choice shows by itself that it was taken. */
  const [done, setDone] = createSignal<"days" | "budget" | null>(null);

  const show = ({ retention, budget_gb }: { retention: string; budget_gb: number | null }) => {
    const kept = retention.startsWith("days:") ? Number(retention.slice("days:".length)) : null;
    const next: Retention = {
      mode: kept !== null ? "days" : retention === "zero_audio" ? "zero_audio" : "keep",
      days: kept ?? saved()?.days ?? DEFAULT_DAYS,
      budget: budget_gb,
    };
    setSaved(next);
    setDays(next.days);
    setBudget(next.budget);
    setError(null);
  };

  const refused = (failure: unknown) => setError({ message: t().failures.retention, details: errorMessage(failure) });
  const load = () => getAudioSettings().then(show).catch(refused);

  onSettled(() => {
    void load();
  });

  const save = async (change: Partial<Retention>, field: "days" | "budget" | null = null) => {
    setDone(null);
    const next = { ...saved()!, ...change };
    try {
      show(await setAudioSettings(next.mode === "days" ? `days:${next.days}` : next.mode, next.budget));
      setDone(field);
    } catch (failure) {
      refused(failure);
    }
  };

  const Saved = (row: { field: "days" | "budget" }) => (
    <span class={STATUS} role="status">
      <Show when={done() === row.field}>
        <Icon name="check" size={14} />
        {t().ai.saved}
      </Show>
    </span>
  );

  return (
    <Section id="retention-title" title={t().retention.title} hint={t().retention.help}>
      <Show when={error()}>
        {(failure) => <FieldError failure={failure()} onRetry={() => void load()} />}
      </Show>
      {/* No default in place of a setting that could not be read: it would pass for the user's choice. */}
      <Show
        when={saved()}
        fallback={
          <Show when={!error()}>
            <p role="status">{t().ai.loading}</p>
          </Show>
        }
      >
        {(current) => (
          <>
            <RadioGroup
              class="grid grid-cols-3 gap-2.5"
              value={current().mode}
              aria-labelledby="retention-title"
              onValueChange={(mode, details) => {
                // The choice moves once the daemon has taken it.
                details.cancel();
                if (mode) void save({ mode: mode as Mode });
              }}
            >
              <For each={modes()}>
                {(mode) => (
                  <Radio
                    class={CHOICE}
                    value={mode.value}
                    aria-labelledby={`retention-${mode.value}`}
                    aria-describedby={`retention-${mode.value}-text`}
                  >
                    <span class="text-label" id={`retention-${mode.value}`}>
                      {mode.label}
                    </span>
                    <span class={HELP} id={`retention-${mode.value}-text`}>
                      {mode.text}
                    </span>
                  </Radio>
                )}
              </For>
            </RadioGroup>
            <Rows>
              <Show when={current().mode === "days"}>
                <SettingRow id="retention-days-label" label={t().retention.daysLabel}>
                  <Saved field="days" />
                  <NumberField
                    value={days()}
                    min={1}
                    max={MAX_DAYS}
                    unit={t().retention.daysUnit}
                    labelledBy="retention-days-label"
                    onChange={setDays}
                    // An emptied field goes back to the number in use.
                    onCommit={(value) => (value === null ? setDays(current().days) : void save({ days: value }, "days"))}
                  />
                </SettingRow>
              </Show>
              <SettingRow id="retention-budget" label={t().retention.budget} help={t().retention.budgetText}>
                <Saved field="budget" />
                <NumberField
                  value={budget()}
                  min={1}
                  max={MAX_BUDGET_GB}
                  unit={t().models.gb}
                  labelledBy="retention-budget"
                  describedBy="retention-budget-help"
                  placeholder={t().retention.noLimit}
                  onChange={setBudget}
                  onCommit={(value) => void save({ budget: value }, "budget")}
                />
              </SettingRow>
            </Rows>
          </>
        )}
      </Show>
    </Section>
  );
}
