import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { Field, FieldLabel } from "@ui-sdk/solid/field";
import { Input } from "@ui-sdk/solid/input";
import { Radio, RadioGroup, RadioIndicator } from "@ui-sdk/solid/radio";
import { Switch, SwitchThumb } from "@ui-sdk/solid/switch";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { createSignal, For, onSettled, Show } from "solid-js";
import { Icon } from "../components/Icon";
import { createModels, ModelCards } from "./Models";
import { sent } from "./privacy";
import { isTextModel, presets, providerLabel } from "./providers";
import type { AiSettingsDto } from "@followgrid/protocol-ts";
import type { JSX } from "@solidjs/web";
import {
  clearAiKey,
  errorMessage,
  getAiSettings,
  listAiModels,
  setAiKey,
  setAiSettings,
  setLocalStrict,
  type AiEngines,
} from "../ipc";

const providers = () => [...presets.map((p) => ({ value: p.id, label: p.name })), { value: "custom", label: t().ai.custom }];

const presetFor = (url: string) => presets.find((p) => p.url === url)?.id ?? "custom";

const languages = () => [
  { value: "auto", label: t().ai.languageAuto },
  { value: "fr", label: "Français" },
  { value: "en", label: "English" },
];

/** One choice of a step as a card: its radio and label, why it is unavailable, and what belongs to it. */
function OptionCard(props: {
  value: string;
  title: string;
  selected: boolean;
  disabled?: boolean;
  note?: string;
  children?: JSX.Element;
}) {
  return (
    <div class="option-card" data-selected={props.selected ? "" : undefined} data-disabled={props.disabled ? "" : undefined}>
      <label data-slot="label" class="option-label">
        <Radio value={props.value} disabled={props.disabled}>
          <RadioIndicator />
        </Radio>
        {props.title}
      </label>
      <Show when={props.note}>{(note) => <p class="hint">{note()}</p>}</Show>
      {props.children}
    </div>
  );
}

/** Local Strict, the engine of each step, and the cloud provider they may use: its model and its key. Choices save on change. */
export function AiSettings() {
  const [loaded, setLoaded] = createSignal(false);
  const [engines, setEngines] = createSignal<AiEngines>({
    speech_engine: "local",
    summary_engine: "off",
    summary_language: "auto",
  });
  const [strict, setStrict] = createSignal(false);
  const [saved, setSaved] = createSignal({ url: "", model: "", stt: "" });
  const [presetId, setPresetId] = createSignal("");
  // Drafts of the Custom fields; they are sent when a field loses focus or Enter is pressed.
  const [baseUrl, setBaseUrl] = createSignal("");
  const [model, setModel] = createSignal("");
  const [sttModel, setSttModel] = createSignal("");
  const [models, setModels] = createSignal<string[]>([]);
  const [modelsNote, setModelsNote] = createSignal<string | null>(null);
  const [keyStored, setKeyStored] = createSignal(false);
  const [apiKey, setApiKey] = createSignal("");
  // The stored key is shown as a state; Replace opens the field for a new one.
  const [replacing, setReplacing] = createSignal(false);
  const store = createModels();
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
    setEngines({
      speech_engine: settings.speech_engine,
      summary_engine: settings.summary_engine,
      summary_language: settings.summary_language,
    });
    setStrict(settings.local_strict);
    setSaved({ url, model: settings.model ?? "", stt: settings.stt_model ?? "" });
    setBaseUrl(url);
    setModel(settings.model ?? "");
    setSttModel(settings.stt_model ?? "");
    setPresetId(url ? presetFor(url) : "");
    setKeyStored(settings.key_stored);
    if (settings.key_stored && url && listedFor !== url) {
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

  // An endpoint without a speech model cannot transcribe, so cloud transcription falls back to this machine.
  const commit = (url: string, chat: string, stt: string) => {
    const current = engines();
    const speech = !stt && current.speech_engine === "cloud" ? "local" : current.speech_engine;
    return run(() => setAiSettings({ ...current, speech_engine: speech }, { url, model: chat, stt }), "settings");
  };

  const pickEngines = (patch: Partial<AiEngines>) =>
    void run(() => setAiSettings({ ...engines(), ...patch }, null), "settings");

  const provider = () => providerLabel(saved().url) ?? "";
  const privacyLine = () => {
    const { audio, text } = sent({
      ...engines(),
      local_strict: strict(),
      base_url: saved().url,
      model: saved().model,
      stt_model: saved().stt,
      key_stored: keyStored(),
    });
    if (audio) return text ? t().ai.privacyBoth(provider()) : t().ai.privacyAudio(provider());
    return text ? t().ai.privacyText(provider()) : t().ai.privacyNone;
  };
  const speechCloudDisabled = () => strict() || !saved().url || !saved().stt;
  const speechCloudNote = () => {
    if (strict()) return t().ai.strictBlocks;
    if (!saved().url) return t().ai.speechCloudNeeds;
    return saved().stt ? undefined : t().ai.speechCloudNoStt(provider());
  };
  const summaryCloudDisabled = () => strict() || !saved().url;
  const summaryCloudNote = () => (strict() ? t().ai.strictBlocks : !saved().url ? t().ai.summaryCloudNeeds : undefined);

  const pickProvider = (id: string) => {
    if (id === presetId()) return;
    const p = presets.find((item) => item.id === id);
    if (p) return void commit(p.url, p.model, p.stt);
    // Custom starts empty and is saved once its URL and model are filled in.
    setPresetId(id);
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
        setReplacing(false);
        return settings;
      },
      "key",
      t().ai.keySaved,
    );
  };

  const preset = () => presets.find((p) => p.id === presetId());

  const modelItems = () => {
    const p = preset();
    // The saved model stays listed even when it cannot write text, so the warning below has something to point at.
    const ids = new Set([...(p ? (p.models ?? [p.model]) : []), ...models().filter(isTextModel), ...(model() ? [model()] : [])]);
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

  const picked = (current: string, change: (value: string) => void) => (value: string | null) =>
    value !== null && value !== current && change(value);

  return (
    <div class="ai-settings">
      <Show when={loaded()} fallback={<p role="status">{t().ai.loading}</p>}>
        <section class="strict-card">
          <span class="strict-plate" aria-hidden="true">
            <Icon name="shield-check" size={18} />
          </span>
          <div class="strict-text">
            <strong id="ai-strict-title">{t().ai.strict}</strong>
            <p id="ai-strict-help">{strict() ? t().ai.strictHelpOn : t().ai.strictHelpOff}</p>
          </div>
          <span class="strict-state" aria-hidden="true">
            {strict() ? t().ai.strictOn : t().ai.strictOff}
          </span>
          <Switch
            checked={strict()}
            disabled={busy()}
            aria-labelledby="ai-strict-title"
            aria-describedby="ai-strict-help"
            onCheckedChange={(on) => void run(() => setLocalStrict(on), "settings")}
          >
            <SwitchThumb />
          </Switch>
        </section>
        <div class="ai-columns">
          <div class="ai-column">
            <section class="ai-step" aria-labelledby="ai-speech-title">
              <h3 id="ai-speech-title">{t().ai.speechTitle}</h3>
              <p class="hint">{t().ai.speechHint}</p>
              <RadioGroup
                aria-labelledby="ai-speech-title"
                value={engines().speech_engine}
                disabled={busy()}
                onValueChange={picked(engines().speech_engine, (value) => pickEngines({ speech_engine: value }))}
              >
                <OptionCard value="local" title={t().ai.speechLocal} selected={engines().speech_engine === "local"}>
                  <ModelCards store={store} family="stt" />
                </OptionCard>
                <OptionCard
                  value="cloud"
                  title={t().ai.speechCloud}
                  selected={engines().speech_engine === "cloud"}
                  disabled={speechCloudDisabled()}
                  note={speechCloudNote()}
                />
                <OptionCard value="off" title={t().ai.speechOff} selected={engines().speech_engine === "off"} />
              </RadioGroup>
            </section>
            <section class="ai-step" aria-labelledby="ai-semantic-title">
              <h3 id="ai-semantic-title">{t().ai.semanticTitle}</h3>
              <p class="hint">{t().ai.semanticHint}</p>
              <ModelCards store={store} family="embeddings" optional />
            </section>
          </div>
          <section class="ai-step" aria-labelledby="ai-summary-title">
            <h3 id="ai-summary-title">{t().ai.summaryTitle}</h3>
            <p class="hint">{t().ai.summaryHint}</p>
            <RadioGroup
              aria-labelledby="ai-summary-title"
              value={engines().summary_engine}
              disabled={busy()}
              onValueChange={picked(engines().summary_engine, (value) => pickEngines({ summary_engine: value }))}
            >
              <OptionCard value="off" title={t().ai.summaryOff} selected={engines().summary_engine === "off"} />
              <OptionCard
                value="cloud"
                title={t().ai.summaryCloud}
                selected={engines().summary_engine === "cloud"}
                disabled={summaryCloudDisabled()}
                note={summaryCloudNote()}
              >
                <Field>
                  <FieldLabel>{t().ai.provider}</FieldLabel>
                  <Select
                    value={presetId()}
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
                <Show when={presetId() === "custom"}>
                  <p class="hint">{t().ai.urlHelp}</p>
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
                    <p class="hint">{t().ai.summaryModelHint}</p>
                    <Show when={saved().model && !isTextModel(saved().model)}>
                      <p class="field-warning" role="status">
                        <Icon name="triangle-alert" size={14} />
                        {t().ai.notTextModel}
                      </p>
                    </Show>
                  </Field>
                </Show>
                <Show when={presetId() === "custom" || preset()?.stt}>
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
                <Show when={modelsNote()}>
                  {(n) => (
                    <div class="hint">
                      <p>{t().ai.modelsFailed}</p>
                      <details class="field-details">
                        <summary>{t().problems.details}</summary>
                        <code>{n()}</code>
                      </details>
                    </div>
                  )}
                </Show>
                <Show when={settingsError()}>
                  {(message) => (
                    <p id="ai-error" role="alert">
                      {message()}
                    </p>
                  )}
                </Show>
                <div class="ai-key">
                  <span class="field-label" id="ai-key-label">
                    {t().ai.apiKey}
                  </span>
                  <Show
                    when={keyStored() && !replacing()}
                    fallback={
                      <form onSubmit={saveKey}>
                        <Input
                          type="password"
                          autocomplete="off"
                          aria-labelledby="ai-key-label"
                          value={apiKey()}
                          disabled={keyLocked() || busy()}
                          aria-invalid={keyError() ? "true" : undefined}
                          aria-describedby={keyError() ? "ai-key-status ai-key-error" : "ai-key-status"}
                          onValueChange={setApiKey}
                        />
                        <p id="ai-key-status" class="hint">
                          {keyLocked() ? t().ai.keyLocked : t().ai.noKey}
                        </p>
                        <div class="key-actions">
                          <Button type="submit" disabled={keyLocked() || busy()}>
                            {t().ai.saveKey}
                          </Button>
                          <Show when={keyStored()}>
                            <Button type="button" data-variant="ghost" onClick={() => (setReplacing(false), setApiKey(""))}>
                              {t().ai.cancelKey}
                            </Button>
                          </Show>
                        </div>
                      </form>
                    }
                  >
                    <div class="key-state">
                      <Icon name="lock" size={14} />
                      <span id="ai-key-status">{t().ai.keyInKeychain}</span>
                      <Button type="button" data-variant="ghost" data-size="sm" disabled={busy()} onClick={() => setReplacing(true)}>
                        {t().ai.replaceKey}
                      </Button>
                      <Button
                        type="button"
                        data-variant="ghost"
                        data-size="sm"
                        disabled={busy()}
                        onClick={() => void run(clearAiKey, "key", t().ai.keyRemoved)}
                      >
                        {t().ai.removeKey}
                      </Button>
                    </div>
                  </Show>
                  <Show when={keyError()}>
                    {(message) => (
                      <p id="ai-key-error" role="alert">
                        {message()}
                      </p>
                    )}
                  </Show>
                </div>
                <Show when={engines().summary_engine === "cloud"}>
                  <Field>
                    <FieldLabel>{t().ai.summaryLanguage}</FieldLabel>
                    <Select
                      value={engines().summary_language}
                      items={languages()}
                      disabled={busy()}
                      onValueChange={(value) => value !== null && pickEngines({ summary_language: value })}
                    >
                      <SelectTrigger>
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        <For each={languages()}>{(item) => <SelectItem value={item.value}>{item.label}</SelectItem>}</For>
                      </SelectContent>
                    </Select>
                  </Field>
                </Show>
                <Show when={saved().url}>
                  <p class="privacy">
                    <Icon name="info" size={14} />
                    {privacyLine()}
                  </p>
                </Show>
              </OptionCard>
            </RadioGroup>
          </section>
        </div>
        <Show when={note()}>{(message) => <p role="status">{message()}</p>}</Show>
      </Show>
    </div>
  );
}
