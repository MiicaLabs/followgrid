import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { Field, FieldLabel } from "@ui-sdk/solid/field";
import { Input } from "@ui-sdk/solid/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { createSignal, For, onSettled, Show } from "solid-js";
import { Models } from "./Models";
import type { AiSettingsDto } from "@followgrid/protocol-ts";
import { clearAiKey, errorMessage, getAiSettings, listAiModels, setAiKey, setAiSettings } from "../ipc";

type Profile = "local" | "byok";

type Preset = {
  id: string;
  name: string;
  url: string;
  model: string;
  stt: string;
  eu: boolean;
  /** Chat models known when the list was checked; the live list adds to them. Defaults to `[model]`. */
  models?: string[];
  /** Month the models and warnings were checked (YYYY-MM); defaults to 2026-11. */
  checked?: string;
  note?: "mistralTraining" | "googleFree" | "anthropicCompat";
};

/** OpenAI-compatible endpoints with the models recommended when they were last checked (see `checked`). Keep the URLs in step with `PRESET_URLS` in the daemon's `llm.rs`. */
const presets: Preset[] = [
  {
    id: "mistral",
    name: "Mistral (EU)",
    url: "https://api.eu.mistral.ai/v1",
    model: "mistral-small-2603",
    stt: "",
    eu: true,
    note: "mistralTraining",
  },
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
  // No speech-to-text endpoint is documented for the next two: they summarise only.
  {
    id: "google",
    name: "Google Gemini (AI Studio)",
    url: "https://generativelanguage.googleapis.com/v1beta/openai",
    model: "gemini-3.8-flash",
    models: ["gemini-4-hydrogen", "gemini-4-carbon", "gemini-3.8-flash", "gemini-3.5-flash-lite"],
    stt: "",
    eu: false,
    checked: "2026-12",
    note: "googleFree",
  },
  {
    id: "anthropic",
    name: "Claude (Anthropic)",
    url: "https://api.anthropic.com/v1",
    model: "claude-sonnet-5-5",
    models: ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"],
    stt: "",
    eu: false,
    checked: "2026-12",
    note: "anthropicCompat",
  },
];

const providers = () => [...presets.map((p) => ({ value: p.id, label: p.name })), { value: "custom", label: t().ai.custom }];

const presetFor = (url: string) => presets.find((p) => p.url === url)?.id ?? "custom";

const profiles = () => [
  { value: "local", label: t().ai.local },
  { value: "byok", label: t().ai.byok },
];

/** Where AI runs, and under it either the local models or the cloud provider, its model and its key. Choices save on change. */
export function AiSettings() {
  const [loaded, setLoaded] = createSignal(false);
  // The branch shown: "byok" without a saved endpoint only asks for a provider.
  const [view, setView] = createSignal<Profile>("local");
  const [saved, setSaved] = createSignal({ url: "", model: "", stt: "" });
  const [provider, setProvider] = createSignal("");
  // Drafts of the Custom fields; they are sent when a field loses focus or Enter is pressed.
  const [baseUrl, setBaseUrl] = createSignal("");
  const [model, setModel] = createSignal("");
  const [sttModel, setSttModel] = createSignal("");
  const [models, setModels] = createSignal<string[]>([]);
  const [modelsNote, setModelsNote] = createSignal<string | null>(null);
  const [keyStored, setKeyStored] = createSignal(false);
  const [apiKey, setApiKey] = createSignal("");
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<{ target: "key" | "settings"; message: string } | null>(null);
  const [note, setNote] = createSignal<string | null>(null);
  // The endpoint whose model list was requested, so a save that keeps it does not read the keychain again.
  let listedFor = "";

  const show = (settings: AiSettingsDto) => {
    const url = settings.base_url ?? "";
    // The live list belongs to one endpoint and needs its stored key.
    if (url !== saved().url || !settings.key_stored) {
      setModels([]);
      setModelsNote(null);
      listedFor = "";
    }
    setView(settings.profile === "byok" ? "byok" : "local");
    setSaved({ url, model: settings.model ?? "", stt: settings.stt_model ?? "" });
    setBaseUrl(url);
    setModel(settings.model ?? "");
    setSttModel(settings.stt_model ?? "");
    setProvider(url ? presetFor(url) : "");
    setKeyStored(settings.key_stored);
    if (settings.profile === "byok" && settings.key_stored && url && listedFor !== url) {
      listedFor = url;
      void loadModels(url);
    }
  };

  onSettled(() => {
    getAiSettings()
      .then(show)
      .catch((failure) => setError({ target: "settings", message: errorMessage(failure) }))
      .finally(() => setLoaded(true));
  });

  const run = async (action: () => Promise<AiSettingsDto>, target: "key" | "settings", done?: string) => {
    setBusy(true);
    setNote(null);
    try {
      show(await action());
      setError(null);
      setNote(done ?? null);
    } catch (failure) {
      setError({ target, message: errorMessage(failure) });
    } finally {
      setBusy(false);
    }
  };

  const commit = (url: string, chat: string, stt: string) => run(() => setAiSettings("byok", url, chat, stt), "settings");

  const pickWhere = (value: Profile) => {
    if (value === "local") return void run(() => setAiSettings("local", null, null, null), "settings");
    const { url, model: chat, stt } = saved();
    if (url) void commit(url, chat, stt);
    else setView("byok");
  };

  const pickProvider = (id: string) => {
    if (id === provider()) return;
    const p = presets.find((item) => item.id === id);
    if (p) return void commit(p.url, p.model, p.stt);
    // Custom starts empty and is saved once its URL and model are filled in.
    setProvider(id);
    setBaseUrl("");
    setModel("");
    setSttModel("");
  };

  const commitCustom = () => {
    const s = saved();
    const same = baseUrl() === s.url && model() === s.model && sttModel() === s.stt;
    if (busy() || same || !baseUrl() || !model()) return;
    void commit(baseUrl(), model(), sttModel());
  };

  const saveKey = (event: SubmitEvent) => {
    event.preventDefault();
    void run(
      async () => {
        const settings = await setAiKey(apiKey());
        setApiKey("");
        return settings;
      },
      "key",
      t().ai.keySaved,
    );
  };

  const preset = () => presets.find((p) => p.id === provider());

  const modelItems = () => {
    const p = preset();
    const ids = new Set([...(p ? (p.models ?? [p.model]) : []), ...models(), ...(model() ? [model()] : [])]);
    return [...ids].map((id) => ({ value: id, label: id }));
  };

  // Only the saved URL is queried, so the stored key never goes to an address typed but not saved.
  // A failure keeps the compiled-in list and shows its text next to it, not as a panel error.
  const loadModels = async (url: string) => {
    try {
      const ids = await listAiModels();
      // A reply that lands after another provider was saved is not that provider's list.
      if (url !== saved().url) return;
      setModels(ids);
      setModelsNote(null);
    } catch (failure) {
      setModelsNote(errorMessage(failure));
    }
  };

  const settingsError = () => (error()?.target === "settings" ? error()?.message : undefined);
  const keyError = () => (error()?.target === "key" ? error()?.message : undefined);
  const invalid = () => (settingsError() ? "true" : undefined);
  const describedBy = () => (settingsError() ? "ai-error" : undefined);
  // The key is stored for the saved endpoint, so it waits for a saved provider and an unsaved Custom URL.
  const keyLocked = () => !saved().url || baseUrl() !== saved().url;

  return (
    <>
      <section class="ai-settings" aria-labelledby="ai-title">
        <h2 id="ai-title">{t().ai.title}</h2>
        <Show when={loaded()} fallback={<p role="status">{t().ai.loading}</p>}>
          <Field>
            <FieldLabel>{t().ai.whereLabel}</FieldLabel>
            <Select
              value={view()}
              items={profiles()}
              disabled={busy()}
              aria-describedby="ai-help"
              onValueChange={(value) => value !== null && pickWhere(value as Profile)}
            >
              <SelectTrigger>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <For each={profiles()}>{(item) => <SelectItem value={item.value}>{item.label}</SelectItem>}</For>
              </SelectContent>
            </Select>
          </Field>
          <p id="ai-help" class="hint">
            {view() === "local" ? t().ai.helpLocal : t().ai.help}
          </p>
          <Show when={view() === "byok"}>
            <Field>
              <FieldLabel>{t().ai.provider}</FieldLabel>
              <Select
                value={provider()}
                items={providers()}
                disabled={busy()}
                aria-describedby={preset() ? "ai-provider-help" : undefined}
                onValueChange={(value) => value !== null && pickProvider(value)}
              >
                <SelectTrigger>
                  <SelectValue placeholder={t().ai.pickProvider} />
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
                  <p class="hint">{t().ai.checked(p().checked ?? "2026-11")}</p>
                  <Show when={p().note}>{(n) => <p class="hint">{t().ai[n()]}</p>}</Show>
                </div>
              )}
            </Show>
            <Show when={provider() === "custom"}>
              <label>
                {t().ai.baseUrl}
                <Input
                  type="text"
                  value={baseUrl()}
                  disabled={busy()}
                  aria-invalid={invalid()}
                  aria-describedby={describedBy()}
                  onValueChange={setBaseUrl}
                  onBlur={commitCustom}
                  onKeyDown={(event) => event.key === "Enter" && commitCustom()}
                />
              </label>
              <label>
                {t().ai.model}
                <Input
                  type="text"
                  value={model()}
                  list="ai-models"
                  disabled={busy()}
                  aria-invalid={invalid()}
                  aria-describedby={describedBy()}
                  onValueChange={setModel}
                  onBlur={commitCustom}
                  onKeyDown={(event) => event.key === "Enter" && commitCustom()}
                />
              </label>
            </Show>
            <Show when={preset()}>
              <Field>
                <FieldLabel>{t().ai.model}</FieldLabel>
                <Select
                  value={saved().model}
                  items={modelItems()}
                  disabled={busy()}
                  aria-invalid={invalid()}
                  aria-describedby={describedBy()}
                  onValueChange={(value) => value !== null && void commit(saved().url, value, saved().stt)}
                >
                  <SelectTrigger>
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    <For each={modelItems()}>{(item) => <SelectItem value={item.value}>{item.label}</SelectItem>}</For>
                  </SelectContent>
                </Select>
              </Field>
            </Show>
            <Show when={provider() === "custom" || preset()?.stt}>
              <label>
                {t().ai.sttModel}
                <Input
                  type="text"
                  value={sttModel()}
                  list="ai-models"
                  disabled={busy()}
                  aria-invalid={invalid()}
                  aria-describedby={describedBy()}
                  onValueChange={setSttModel}
                  onBlur={commitCustom}
                  onKeyDown={(event) => event.key === "Enter" && commitCustom()}
                />
              </label>
            </Show>
            <datalist id="ai-models">
              <For each={models()}>{(id) => <option value={id} />}</For>
            </datalist>
            <Show when={modelsNote()}>{(n) => <p class="hint">{t().ai.modelsFailed(n())}</p>}</Show>
          </Show>
          <Show when={settingsError()}>
            {(message) => (
              <p id="ai-error" role="alert">
                {message()}
              </p>
            )}
          </Show>
          <Show when={view() === "byok"}>
            <form onSubmit={saveKey}>
              <label>
                {t().ai.apiKey}
                <Input
                  type="password"
                  autocomplete="off"
                  value={apiKey()}
                  disabled={keyLocked() || busy()}
                  aria-invalid={keyError() ? "true" : undefined}
                  aria-describedby={keyError() ? "ai-key-status ai-key-error" : "ai-key-status"}
                  onValueChange={setApiKey}
                />
              </label>
              <p id="ai-key-status" class="hint">
                {keyLocked() ? t().ai.keyLocked : keyStored() ? t().ai.keyStored : t().ai.noKey}
              </p>
              <Button type="submit" disabled={keyLocked() || busy()}>
                {keyStored() ? t().ai.replaceKey : t().ai.saveKey}
              </Button>
              <Show when={keyStored()}>
                <Button type="button" disabled={busy()} onClick={() => void run(clearAiKey, "key", t().ai.keyRemoved)}>
                  {t().ai.removeKey}
                </Button>
              </Show>
            </form>
            <Show when={keyError()}>
              {(message) => (
                <p id="ai-key-error" role="alert">
                  {message()}
                </p>
              )}
            </Show>
          </Show>
          <Show when={note()}>{(message) => <p role="status">{message()}</p>}</Show>
        </Show>
      </section>
      <Show when={loaded()}>
        <Show when={view() === "local"} fallback={<Models families={["stt", "embeddings"]} title={t().ai.onDevice} />}>
          <Models />
        </Show>
      </Show>
    </>
  );
}
