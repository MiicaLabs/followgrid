import { Icon } from "../components/Icon";
import { t } from "../i18n";
import { Input } from "@ui-sdk/solid/input";
import { createSignal, onSettled, Show } from "solid-js";
import { errorMessage, getAudioSettings, setAudioSettings } from "../ipc";
import { Details } from "../components/Details";
import { type Failure, FieldError, RowSelect, Section, SettingRow } from "./SettingRow";

type Mode = "keep" | "days" | "zero_audio";

const modes = () => [
  { value: "keep", label: t().retention.forever },
  { value: "days", label: t().retention.days },
  { value: "zero_audio", label: t().retention.zeroAudio },
];

const DEFAULT_DAYS = "30";

/** Which row a save or a failure belongs to; `null` for the whole section. */
type Field = "mode" | "days" | "budget" | null;

export function RetentionSettings() {
  const [loaded, setLoaded] = createSignal(false);
  const [mode, setMode] = createSignal<Mode>("keep");
  const [days, setDays] = createSignal(DEFAULT_DAYS);
  const [budget, setBudget] = createSignal("");
  const [error, setError] = createSignal<({ field: Field } & Failure) | null>(null);
  const [saved, setSaved] = createSignal<Field>(null);

  const show = (retention: string, budgetGb: number | null) => {
    if (retention.startsWith("days:")) {
      setMode("days");
      setDays(retention.slice("days:".length));
    } else {
      setMode(retention === "zero_audio" ? "zero_audio" : "keep");
    }
    setBudget(budgetGb === null ? "" : String(budgetGb));
  };

  const load = () =>
    getAudioSettings()
      .then((settings) => {
        show(settings.retention, settings.budget_gb);
        setError(null);
        setLoaded(true);
      })
      .catch((failure) => setError({ field: null, message: t().failures.retention, details: errorMessage(failure) }));

  onSettled(() => {
    void load();
  });

  // Saved on each change, like the AI settings: a choice, or a number once its field is left.
  const save = async (field: Field) => {
    setSaved(null);
    const gb = budget().trim() === "" ? null : Number(budget());
    const count = Number(days());
    const badDays = mode() === "days" && !Number.isInteger(count);
    if (badDays || (gb !== null && !Number.isInteger(gb))) {
      setError({ field: badDays ? "days" : "budget", message: t().retention.wholeNumbers, details: null });
      return;
    }
    try {
      const settings = await setAudioSettings(mode() === "days" ? `days:${count}` : mode(), gb);
      show(settings.retention, settings.budget_gb);
      setError(null);
      setSaved(field);
    } catch (failure) {
      setError({ field: null, message: t().failures.retention, details: errorMessage(failure) });
    }
  };

  const saveOnEnter = (field: Field) => (event: KeyboardEvent) => event.key === "Enter" && void save(field);

  const message = (field: Field) => {
    const current = error();
    return current && current.field === field ? current : undefined;
  };

  const Problem = (problem: { field: Field }) => (
    <Show when={message(problem.field)}>
      {(current) => (
        <FieldError id="retention-error" failure={current()} onRetry={problem.field === null ? () => void load() : undefined} />
      )}
    </Show>
  );

  const Saved = (done: { field: Field }) => (
    <span class="set-saved" role="status">
      <Show when={saved() === done.field}>{t().ai.saved}</Show>
    </span>
  );

  const number = (field: "days" | "budget", value: () => string, set: (value: string) => void) => (
    <>
      <Saved field={field} />
      <Input
        type="number"
        min="1"
        max={field === "days" ? "3650" : "10000"}
        value={value()}
        placeholder={field === "budget" ? t().retention.noLimit : undefined}
        aria-labelledby={`retention-${field}`}
        aria-invalid={message(field) ? "true" : undefined}
        aria-describedby={message(field) ? "retention-error" : undefined}
        onValueChange={set}
        onBlur={() => void save(field)}
        onKeyDown={saveOnEnter(field)}
      />
    </>
  );

  return (
    <Section id="retention-title" title={t().retention.title} hint={t().retention.help}>
      {/* No default in place of a setting that could not be read: it would pass for the user's choice. */}
      <Show
        when={loaded()}
        fallback={
          <SettingRow
            help={error() ? undefined : <span role="status">{t().ai.loading}</span>}
            below={error() ? <Problem field={null} /> : undefined}
          />
        }
      >
        <SettingRow id="retention-mode" label={t().retention.keepLabel} below={<Problem field={null} />}>
          <Saved field="mode" />
          <RowSelect
            value={mode()}
            items={modes()}
            labelledBy="retention-mode"
            onChange={(value) => {
              if (value === mode()) return;
              setMode(value as Mode);
              void save("mode");
            }}
          />
        </SettingRow>
        <Show when={mode() === "days"}>
          <SettingRow id="retention-days" label={t().retention.daysLabel} below={<Problem field="days" />}>
            {number("days", days, setDays)}
          </SettingRow>
        </Show>
        <SettingRow
          id="retention-budget"
          label={t().retention.budget}
          below={
            <>
              <Problem field="budget" />
              <Details>
                <p>{t().retention.more}</p>
              </Details>
            </>
          }
        >
          {number("budget", budget, setBudget)}
        </SettingRow>
      </Show>
    </Section>
  );
}
