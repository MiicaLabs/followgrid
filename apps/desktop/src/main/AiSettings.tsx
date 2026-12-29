import { Radio, RadioGroup, RadioIndicator } from "@ui-sdk/solid/radio";
import { Switch, SwitchThumb } from "@ui-sdk/solid/switch";
import type { JSX } from "@solidjs/web";
import { createSignal, onSettled, Show } from "solid-js";
import type { AiSettingsDto } from "@followgrid/protocol-ts";
import { Icon } from "../components/Icon";
import { Notice } from "../components/Notice";
import { t } from "../i18n";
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
import { createModels, ModelRows } from "./Models";
import { sent } from "./privacy";
import { ProviderRows } from "./ProviderRows";
import { presets, providerLabel } from "./providers";
import { Details, RowSelect, Section, SettingRow } from "./SettingRow";

const languages = () => [
  { value: "auto", label: t().ai.languageAuto },
  { value: "fr", label: "Français" },
  { value: "en", label: "English" },
];

/** Where a failure shows. */
type Target = "load" | "strict" | "speech" | "summary" | "provider" | "key";

/** One choice of a list: its radio and label, why it is unavailable, and what belongs to it. */
function Choice(props: {
  id: string;
  value: string;
  title: string;
  disabled?: boolean;
  note?: string;
  badge?: string;
  children?: JSX.Element;
}) {
  return (
    <div class="set-choice" data-disabled={props.disabled ? "" : undefined}>
      <label data-slot="label">
        <Radio value={props.value} disabled={props.disabled} aria-describedby={props.note ? props.id : undefined}>
          <RadioIndicator />
        </Radio>
        {props.title}
        <Show when={props.badge}>
          <span class="badge" data-tone="status">
            {props.badge}
          </span>
        </Show>
      </label>
      <div class="set-choice-body">
        <Show when={props.note}>
          <p id={props.id} class="set-help">
            {props.note}
          </p>
        </Show>
        {props.children}
      </div>
    </div>
  );
}

/** Local Strict, the engine of each step, and the cloud provider they may use. Choices save on change. */
export function AiSettings() {
  const [loaded, setLoaded] = createSignal(false);
  const [engines, setEngines] = createSignal<AiEngines>({
    speech_engine: "local",
    summary_engine: "off",
    summary_language: "auto",
  });
  const [strict, setStrict] = createSignal(false);
  const [saved, setSaved] = createSignal({ url: "", model: "", stt: "" });
  const [models, setModels] = createSignal<string[]>([]);
  const [modelsNote, setModelsNote] = createSignal<string | null>(null);
  const [keyStored, setKeyStored] = createSignal(false);
  // A provider that still needs setting up stays on screen for as long as the tab is open.
  const [setup, setSetup] = createSignal(false);
  const store = createModels();
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<{ target: Target; message: string } | null>(null);
  const [keyNote, setKeyNote] = createSignal<string | null>(null);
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
    setKeyStored(settings.key_stored);
    if (!url || !settings.key_stored) setSetup(true);
    if (settings.key_stored && url && listedFor !== url) {
      listedFor = url;
      void loadModels(url);
    }
  };

  onSettled(() => {
    getAiSettings()
      .then(show)
      .catch((failure) => setError({ target: "load", message: errorMessage(failure) }))
      .finally(() => setLoaded(true));
  });

  const run = async (action: () => Promise<AiSettingsDto>, target: Target) => {
    setBusy(true);
    setKeyNote(null);
    try {
      show(await action());
      setError(null);
      return true;
    } catch (failure) {
      setError({ target, message: errorMessage(failure) });
      return false;
    } finally {
      setBusy(false);
    }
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

  // An endpoint without a speech model cannot transcribe, so cloud transcription falls back to this machine.
  const commit = (url: string, chat: string, stt: string) => {
    const current = engines();
    const speech = !stt && current.speech_engine === "cloud" ? "local" : current.speech_engine;
    return run(() => setAiSettings({ ...current, speech_engine: speech }, { url, model: chat, stt }), "provider");
  };

  const pickEngines = (patch: Partial<AiEngines>) =>
    void run(() => setAiSettings({ ...engines(), ...patch }, null), patch.speech_engine ? "speech" : "summary");

  const picked = (current: string, change: (value: string) => void) => (value: string | null) =>
    value !== null && value !== current && change(value);

  const failure = (target: Target) => {
    const current = error();
    return current?.target === target ? current.message : undefined;
  };

  const Problem = (problem: { target: Target }) => (
    <Show when={failure(problem.target)}>
      <p class="field-error" role="alert">
        <Icon name="circle-alert" size={14} />
        {failure(problem.target)}
      </p>
    </Show>
  );

  const provider = () => providerLabel(saved().url) ?? "";
  // What leaves this Mac with these settings, said where the cloud is chosen.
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

  // What the provider may do with the meetings; nothing reaches it under Local Strict.
  const warning = () => {
    const note = presets.find((p) => p.url === saved().url)?.note;
    return !strict() && note && note !== "anthropicCompat" ? t().ai[note] : undefined;
  };
  const sttModels = () => store.models().filter((model) => model.family === "stt");
  const speechCloud = () => engines().speech_engine === "cloud";
  const summaryCloud = () => engines().summary_engine === "cloud";
  const providerShown = () => setup() || summaryCloud() || speechCloud();

  const providerRows = () => (
    <ProviderRows
      id="ai-summary"
      url={saved().url}
      model={saved().model}
      stt={saved().stt}
      keyStored={keyStored()}
      busy={busy()}
      models={models()}
      modelsNote={modelsNote()}
      error={failure("provider")}
      keyError={failure("key")}
      keyNote={keyNote()}
      onSave={(url, model, stt) => void commit(url, model, stt)}
      onKey={async (key) => {
        const done = await run(() => setAiKey(key), "key");
        if (done) setKeyNote(t().ai.keySaved);
        return done;
      }}
      onRemoveKey={async () => {
        const done = await run(clearAiKey, "key");
        if (done) setKeyNote(t().ai.keyRemoved);
        return done;
      }}
    >
      <Show when={summaryCloud()}>
        <SettingRow id="ai-language" label={t().ai.summaryLanguage}>
          <RowSelect
            value={engines().summary_language}
            items={languages()}
            disabled={busy()}
            labelledBy="ai-language"
            onChange={(value) => pickEngines({ summary_language: value as AiEngines["summary_language"] })}
          />
        </SettingRow>
      </Show>
    </ProviderRows>
  );

  return (
    <div class="set-page">
      <Show when={loaded()} fallback={<p role="status">{t().ai.loading}</p>}>
        <Problem target="load" />
        <Section id="ai-strict">
          <SettingRow
            id="ai-strict-title"
            label={t().ai.strict}
            help={strict() ? t().ai.strictHelpOn : t().ai.strictHelpOff}
            below={
              <>
                <Show when={strict()}>
                  <Details>
                    <p>{t().ai.strictMore}</p>
                  </Details>
                </Show>
                <Problem target="strict" />
              </>
            }
          >
            <Switch
              checked={strict()}
              disabled={busy()}
              aria-labelledby="ai-strict-title"
              aria-describedby="ai-strict-title-help"
              onCheckedChange={(on) => void run(() => setLocalStrict(on), "strict")}
            >
              <SwitchThumb />
            </Switch>
          </SettingRow>
        </Section>

        <section class="set-section" aria-labelledby="ai-speech-title">
          <h2 id="ai-speech-title">{t().ai.speechTitle}</h2>
          <RadioGroup
            class="surface set-list"
            aria-labelledby="ai-speech-title"
            value={engines().speech_engine}
            disabled={busy()}
            onValueChange={picked(engines().speech_engine, (value) =>
              pickEngines({ speech_engine: value as AiEngines["speech_engine"] }),
            )}
          >
            <Choice
              id="ai-speech-local"
              value="local"
              title={t().ai.speechLocal}
              badge={sttModels().some((model) => model.installed) ? t().models.installed : undefined}
            >
              <Show when={engines().speech_engine === "local" || sttModels().some(store.busy)}>
                <ModelRows store={store} family="stt" help={t().ai.speechLocalHelp} />
              </Show>
            </Choice>
            <Choice
              id="ai-speech-cloud"
              value="cloud"
              title={t().ai.speechCloud}
              disabled={speechCloudDisabled()}
              note={speechCloudNote()}
            >
              <Show when={speechCloud() && !summaryCloud()}>
                <p class="set-help">{privacyLine()}</p>
              </Show>
            </Choice>
            <Choice id="ai-speech-off" value="off" title={t().ai.speechOff} />
          </RadioGroup>
          <Problem target="speech" />
        </section>

        <section class="set-section" aria-labelledby="ai-summary-title">
          <h2 id="ai-summary-title">{t().ai.summaryTitle}</h2>
          <Show when={warning()}>
            <Notice role="status">{warning()}</Notice>
          </Show>
          <RadioGroup
            class="surface set-list"
            aria-labelledby="ai-summary-title"
            value={engines().summary_engine}
            disabled={busy()}
            onValueChange={picked(engines().summary_engine, (value) =>
              pickEngines({ summary_engine: value as AiEngines["summary_engine"] }),
            )}
          >
            <Choice id="ai-summary-off" value="off" title={t().ai.summaryOff} />
            <Choice
              id="ai-summary-cloud"
              value="cloud"
              title={saved().url ? t().ai.summaryBy(provider()) : t().ai.summaryCloud}
              disabled={summaryCloudDisabled()}
              note={summaryCloudNote()}
            >
              <Show when={summaryCloud() && saved().url}>
                <p class="set-help">{privacyLine()}</p>
              </Show>
              <Show when={providerShown()} fallback={<Details label={t().ai.providerAndKey}>{providerRows()}</Details>}>
                {providerRows()}
              </Show>
            </Choice>
          </RadioGroup>
          <Problem target="summary" />
        </section>

        <div class="surface set-list">
          <ModelRows store={store} family="embeddings" label={t().ai.semanticTitle} help={t().ai.semanticHint} installedBadge />
        </div>
      </Show>
    </div>
  );
}
