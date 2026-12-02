import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { Field, FieldLabel } from "@ui-sdk/solid/field";
import { Input } from "@ui-sdk/solid/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { createSignal, For, onSettled, Show } from "solid-js";
import type { AiSettingsDto } from "@followgrid/protocol-ts";
import { clearAiKey, errorMessage, getAiSettings, listAiModels, setAiKey, setAiSettings } from "../ipc";

type Profile = "local" | "byok";

/** OpenAI-compatible endpoints with the models recommended when they were last checked (see `checked`). */
const presets = [
  { id: "mistral", name: "Mistral (EU)", url: "https://api.eu.mistral.ai/v1", model: "mistral-small-2603", stt: "", eu: true },
  {
    id: "scaleway",
    name: "Scaleway",
    url: "https://api.scaleway.ai/v1",
    model: "mistral-small-3.2-24b-instruct-2506",
    stt: "whisper-large-v3",
    eu: true,
  },
  {
    id: "ovhcloud",
    name: "OVHcloud",
    url: "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1",
    model: "Mistral-Small-3.2-24B-Instruct-2506",
    stt: "whisper-large-v3",
    eu: true,
  },
  // whisper-1 is the OpenAI speech model that returns timed segments.
  { id: "openai", name: "OpenAI", url: "https://api.openai.com/v1", model: "gpt-5-mini", stt: "whisper-1", eu: false },
];

const providers = () => [...presets.map((p) => ({ value: p.id, label: p.name })), { value: "custom", label: t().ai.custom }];

const presetFor = (url: string) => presets.find((p) => p.url === url)?.id ?? "custom";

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
  const [provider, setProvider] = createSignal("custom");
  const [savedUrl, setSavedUrl] = createSignal("");
  const [models, setModels] = createSignal<string[]>([]);
  const [keyStored, setKeyStored] = createSignal(false);
  const [apiKey, setApiKey] = createSignal("");
  const [error, setError] = createSignal<string | null>(null);
  const [saved, setSaved] = createSignal<string | null>(null);

  const show = (settings: AiSettingsDto) => {
    setProfile(settings.profile === "byok" ? "byok" : "local");
    setBaseUrl(settings.base_url ?? "");
    setModel(settings.model ?? "");
    setSttModel(settings.stt_model ?? "");
    setSavedUrl(settings.base_url ?? "");
    setProvider(presetFor(settings.base_url ?? ""));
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

  const pickProvider = (id: string) => {
    setProvider(id);
    const preset = presets.find((p) => p.id === id);
    if (!preset) return;
    setBaseUrl(preset.url);
    setModel(preset.model);
    setSttModel(preset.stt);
    setModels([]);
  };

  const preset = () => presets.find((p) => p.id === provider());

  // Only the saved URL is queried, so the stored key never goes to an address typed but not saved.
  const loadModels = async () => {
    setSaved(null);
    try {
      const ids = await listAiModels();
      setModels(ids);
      setError(null);
      setSaved(t().ai.modelsFound(ids.length));
    } catch (failure) {
      setError(errorMessage(failure));
    }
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
            <Field>
              <FieldLabel>{t().ai.provider}</FieldLabel>
              <Select
                value={provider()}
                items={providers()}
                aria-describedby={preset() ? "ai-provider-help" : undefined}
                onValueChange={(value) => value !== null && pickProvider(value)}
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <For each={providers()}>{(item) => <SelectItem value={item.value}>{item.label}</SelectItem>}</For>
                </SelectContent>
              </Select>
            </Field>
            <Show when={preset()}>
              {(p) => (
                <div id="ai-provider-help" class="ai-provider">
                  <span class="ai-region" data-eu={p().eu ? "true" : undefined}>
                    {p().eu ? t().ai.regionEu : t().ai.regionUs}
                  </span>
                  <p class="hint">{t().ai.checked}</p>
                  <Show when={p().id === "mistral"}>
                    <p class="hint">{t().ai.mistralTraining}</p>
                  </Show>
                </div>
              )}
            </Show>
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
                list="ai-models"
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
                list="ai-models"
                aria-invalid={invalid()}
                aria-describedby={describedBy()}
                onValueChange={setSttModel}
              />
            </label>
            <datalist id="ai-models">
              <For each={models()}>{(id) => <option value={id} />}</For>
            </datalist>
            <Button type="button" disabled={!savedUrl() || baseUrl() !== savedUrl()} onClick={() => void loadModels()}>
              {t().ai.loadModels}
            </Button>
            <Show when={baseUrl() !== savedUrl()}>
              <p class="hint">{t().ai.saveFirst}</p>
            </Show>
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
