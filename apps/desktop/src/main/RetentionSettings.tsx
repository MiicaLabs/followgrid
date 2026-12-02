import { Button } from "@ui-sdk/solid/button";
import { Field, FieldLabel } from "@ui-sdk/solid/field";
import { Input } from "@ui-sdk/solid/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { createSignal, For, onSettled, Show } from "solid-js";
import { errorMessage, getAudioSettings, setAudioSettings } from "../ipc";

type Mode = "keep" | "days" | "zero_audio";

const MODES = [
  { value: "keep", label: "Forever" },
  { value: "days", label: "For a number of days" },
  { value: "zero_audio", label: "Delete once the transcript is ready" },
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

  const save = async (event: SubmitEvent) => {
    event.preventDefault();
    setSaved(false);
    const gb = budget().trim() === "" ? null : Number(budget());
    const count = Number(days());
    if ((gb !== null && !Number.isInteger(gb)) || (mode() === "days" && !Number.isInteger(count))) {
      setError("Enter whole numbers only.");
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
    <form class="retention" aria-labelledby="retention-title" onSubmit={save}>
      <h2 id="retention-title">Audio retention</h2>
      <Show when={loaded()} fallback={<p role="status">Loading…</p>}>
        <Field>
          <FieldLabel>Keep the audio of new meetings</FieldLabel>
          <Select
            value={mode()}
            items={MODES}
            aria-describedby="retention-help"
            onValueChange={(value) => value !== null && setMode(value as Mode)}
          >
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <For each={MODES}>{(item) => <SelectItem value={item.value}>{item.label}</SelectItem>}</For>
            </SelectContent>
          </Select>
        </Field>
        <Show when={mode() === "days"}>
          <label>
            Days
            <Input
              type="number"
              min="1"
              max="3650"
              value={days()}
              aria-invalid={error() ? "true" : undefined}
              aria-describedby={error() ? "retention-error" : undefined}
              onValueChange={setDays}
            />
          </label>
        </Show>
        <label>
          Disk budget in GB (empty for no limit)
          <Input
            type="number"
            min="1"
            max="10000"
            value={budget()}
            aria-invalid={error() ? "true" : undefined}
            aria-describedby={error() ? "retention-error" : undefined}
            onValueChange={setBudget}
          />
        </label>
        <p id="retention-help" class="hint">
          Applies to meetings recorded from now on. Deleted audio cannot be recovered, and the
          transcript and notes are kept. With a budget, the least recently used audio is deleted
          first when the limit is exceeded.
        </p>
        <Button type="submit">Save</Button>
        <Show when={error()}>
          {(message) => (
            <p id="retention-error" role="alert">
              {message()}
            </p>
          )}
        </Show>
        <Show when={saved()}>
          <p role="status">Saved.</p>
        </Show>
      </Show>
    </form>
  );
}
