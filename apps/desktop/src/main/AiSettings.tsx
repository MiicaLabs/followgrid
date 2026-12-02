import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { Field, FieldLabel } from "@ui-sdk/solid/field";
import { Input } from "@ui-sdk/solid/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { createSignal, For, onSettled, Show } from "solid-js";
import type { AiSettingsDto } from "@followgrid/protocol-ts";
import { clearAiKey, errorMessage, getAiSettings, setAiKey, setAiSettings } from "../ipc";

type Profile = "local" | "byok";

const profiles = () => [
  { value: "local", label: t().ai.local },
  { value: "byok", label: t().ai.byok },
];

export function AiSettings() {
  const [loaded, setLoaded] = createSignal(false);
  const [profile, setProfile] = createSignal<Profile>("local");
  const [baseUrl, setBaseUrl] = createSignal("");
  const [model, setModel] = createSignal("");
  const [sttModel, setSttModel] = createSignal("");
  const [keyStored, setKeyStored] = createSignal(false);
  const [apiKey, setApiKey] = createSignal("");
  const [error, setError] = createSignal<string | null>(null);
  const [saved, setSaved] = createSignal<string | null>(null);

  const show = (settings: AiSettingsDto) => {
    setProfile(settings.profile === "byok" ? "byok" : "local");
    setBaseUrl(settings.base_url ?? "");
    setModel(settings.model ?? "");
    setSttModel(settings.stt_model ?? "");
    setKeyStored(settings.key_stored);
  };

  onSettled(() => {
    getAiSettings()
      .then(show)
      .catch((failure) => setError(errorMessage(failure)))
      .finally(() => setLoaded(true));
  });

  const run = async (action: () => Promise<AiSettingsDto>, done: string) => {
    setSaved(null);
    try {
      show(await action());
      setError(null);
      setSaved(done);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const save = (event: SubmitEvent) => {
    event.preventDefault();
    const byok = profile() === "byok";
    void run(
      () =>
        setAiSettings(
          profile(),
          byok ? baseUrl() : null,
          byok ? model() : null,
          byok ? sttModel() : null,
        ),
      t().ai.saved,
    );
  };

  const saveKey = (event: SubmitEvent) => {
    event.preventDefault();
    void run(async () => {
      const settings = await setAiKey(apiKey());
      setApiKey("");
      return settings;
    }, t().ai.keySaved);
  };

  const invalid = () => (error() ? "true" : undefined);
  const describedBy = () => (error() ? "ai-error" : undefined);

  return (
    <section class="ai-settings" aria-labelledby="ai-title">
      <h2 id="ai-title">{t().ai.title}</h2>
      <Show when={loaded()} fallback={<p role="status">{t().ai.loading}</p>}>
        <form onSubmit={save}>
          <Field>
            <FieldLabel>{t().ai.whereLabel}</FieldLabel>
            <Select
              value={profile()}
              items={profiles()}
              aria-describedby="ai-help"
              onValueChange={(value) => value !== null && setProfile(value as Profile)}
            >
              <SelectTrigger>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <For each={profiles()}>{(item) => <SelectItem value={item.value}>{item.label}</SelectItem>}</For>
              </SelectContent>
            </Select>
          </Field>
          <Show when={profile() === "byok"}>
            <label>
              {t().ai.baseUrl}
              <Input
                type="text"
                value={baseUrl()}
                aria-invalid={invalid()}
                aria-describedby={describedBy()}
                onValueChange={setBaseUrl}
              />
            </label>
            <label>
              {t().ai.model}
              <Input
                type="text"
                value={model()}
                aria-invalid={invalid()}
                aria-describedby={describedBy()}
                onValueChange={setModel}
              />
            </label>
            <label>
              {t().ai.sttModel}
              <Input
                type="text"
                value={sttModel()}
                aria-invalid={invalid()}
                aria-describedby={describedBy()}
                onValueChange={setSttModel}
              />
            </label>
          </Show>
          <p id="ai-help" class="hint">
            {t().ai.help}
          </p>
          <Button type="submit">{t().ai.save}</Button>
        </form>
        <form onSubmit={saveKey}>
          <label>
            {t().ai.apiKey}
            <Input
              type="password"
              autocomplete="off"
              value={apiKey()}
              aria-invalid={invalid()}
              aria-describedby="ai-key-status"
              onValueChange={setApiKey}
            />
          </label>
          <p id="ai-key-status" class="hint">
            {keyStored() ? t().ai.keyStored : t().ai.noKey}
          </p>
          <Button type="submit">{keyStored() ? t().ai.replaceKey : t().ai.saveKey}</Button>
          <Show when={keyStored()}>
            <Button type="button" onClick={() => void run(clearAiKey, t().ai.keyRemoved)}>
              {t().ai.removeKey}
            </Button>
          </Show>
        </form>
        <Show when={error()}>
          {(message) => (
            <p id="ai-error" role="alert">
              {message()}
            </p>
          )}
        </Show>
        <Show when={saved()}>
          {(message) => <p role="status">{message()}</p>}
        </Show>
      </Show>
    </section>
  );
}
