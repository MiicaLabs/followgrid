import { Icon } from "../components/Icon";
import { t } from "../i18n";
import { Field, FieldLabel } from "@ui-sdk/solid/field";
import { Input } from "@ui-sdk/solid/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { createSignal, For, onSettled, Show } from "solid-js";
import { errorMessage, getAudioSettings, setAudioSettings } from "../ipc";

type Mode = "keep" | "days" | "zero_audio";

const modes = () => [
  { value: "keep", label: t().retention.forever },
  { value: "days", label: t().retention.days },
  { value: "zero_audio", label: t().retention.zeroAudio },
];

const DEFAULT_DAYS = "30";

export function RetentionSettings() {
  const [loaded, setLoaded] = createSignal(false);
  const [mode, setMode] = createSignal<Mode>("keep");
  const [days, setDays] = createSignal(DEFAULT_DAYS);
  const [budget, setBudget] = createSignal("");
  const [error, setError] = createSignal<string | null>(null);
  const [saved, setSaved] = createSignal(false);

  const show = (retention: string, budgetGb: number | null) => {
    if (retention.startsWith("days:")) {
      setMode("days");
      setDays(retention.slice("days:".length));
    } else {
      setMode(retention === "zero_audio" ? "zero_audio" : "keep");
    }
    setBudget(budgetGb === null ? "" : String(budgetGb));
  };

  onSettled(() => {
    getAudioSettings()
      .then((settings) => show(settings.retention, settings.budget_gb))
      .catch((failure) => setError(errorMessage(failure)))
      .finally(() => setLoaded(true));
  });

  // Saved on each change, like the AI settings: a choice, or a number once its field is left.
  const save = async () => {
    setSaved(false);
    const gb = budget().trim() === "" ? null : Number(budget());
    const count = Number(days());
    if ((gb !== null && !Number.isInteger(gb)) || (mode() === "days" && !Number.isInteger(count))) {
      setError(t().retention.wholeNumbers);
      return;
    }
    try {
      const settings = await setAudioSettings(mode() === "days" ? `days:${count}` : mode(), gb);
      show(settings.retention, settings.budget_gb);
      setError(null);
      setSaved(true);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  return (
    <form
      class="settings-step retention"
      aria-labelledby="retention-title"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <h2 id="retention-title">{t().retention.title}</h2>
      <p id="retention-help" class="hint">
        {t().retention.help}
      </p>
      <Show when={loaded()} fallback={<p role="status">{t().ai.loading}</p>}>
        <Field>
          <FieldLabel>{t().retention.keepLabel}</FieldLabel>
          <Select
            value={mode()}
            items={modes()}
            aria-describedby="retention-help"
            onValueChange={(value) => {
              if (value === null || value === mode()) return;
              setMode(value as Mode);
              void save();
            }}
          >
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <For each={modes()}>{(item) => <SelectItem value={item.value}>{item.label}</SelectItem>}</For>
            </SelectContent>
          </Select>
        </Field>
        <Show when={mode() === "days"}>
          <label>
            {t().retention.daysLabel}
            <Input
              type="number"
              min="1"
              max="3650"
              value={days()}
              aria-invalid={error() ? "true" : undefined}
              aria-describedby={error() ? "retention-error" : undefined}
              onValueChange={setDays}
              onBlur={() => void save()}
            />
          </label>
        </Show>
        <label>
          {t().retention.budget}
          <Input
            type="number"
            min="1"
            max="10000"
            value={budget()}
            aria-invalid={error() ? "true" : undefined}
            aria-describedby={error() ? "retention-error" : undefined}
            onValueChange={setBudget}
            onBlur={() => void save()}
          />
        </label>
        <Show when={error()}>
          {(message) => (
            <p id="retention-error" class="field-error" role="alert">
              <Icon name="circle-alert" size={14} />
              {message()}
            </p>
          )}
        </Show>
        <Show when={saved()}>
          <p role="status">{t().ai.saved}</p>
        </Show>
      </Show>
    </form>
  );
}
