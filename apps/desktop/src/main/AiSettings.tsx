import { Radio, RadioGroup, RadioIndicator } from "@ui-sdk/solid/radio";
import { Switch, SwitchThumb } from "@ui-sdk/solid/switch";
import type { JSX } from "@solidjs/web";
import { createSignal, onSettled, Show } from "solid-js";
import type { AiSettingsDto } from "@followgrid/protocol-ts";
import { Icon } from "../components/Icon";
import { Notice } from "../components/Notice";
import { language, t } from "../i18n";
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
import { settingsProblem } from "./errorView";
import { onThisMac, sent } from "./privacy";
import { ProviderRows } from "./ProviderRows";
import { presets, providerLabel, retirement, timedByPassage } from "./providers";
import { Details, type Failure, FieldError, RowSelect, Section, SettingRow } from "./SettingRow";

const languages = () => [
  { value: "auto", label: t().ai.languageAuto },
  { value: "fr", label: "Français" },
  { value: "en", label: "English" },
];

/** The two steps that may use a provider, each with its own. */
type Step = "summary" | "speech";

/** Where a failure shows. */
type Target = "load" | "strict" | "speech" | "summary" | "provider" | "key" | "speechProvider" | "speechKey";

type Endpoint = { url: string; model: string; keyStored: boolean };
/** A provider's live model list, and why it could not be read. */
type List = { ids: string[]; note: string | null };

const NO_LIST: List = { ids: [], note: null };

/** The daemon's English refusal of a saved value or key, in the app's language. */
function worded(message: string): Failure {
  const errors = t().ai.errors;
  const known = settingsProblem(message);
  return known ? { message: errors[known], details: null } : { message: errors.other, details: message };
}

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

/** Local Strict, the engine of each step, and the provider each may use. Choices save on change. */
export function AiSettings() {
  const [loaded, setLoaded] = createSignal(false);
  const [engines, setEngines] = createSignal<AiEngines>({
    speech_engine: "local",
    summary_engine: "off",
    summary_language: "auto",
  });
  const [strict, setStrict] = createSignal(false);
  const [saved, setSaved] = createSignal<Record<Step, Endpoint>>({
    summary: { url: "", model: "", keyStored: false },
    speech: { url: "", model: "", keyStored: false },
  });
  const [lists, setLists] = createSignal<Record<Step, List>>({ summary: NO_LIST, speech: NO_LIST });
  // A provider that still needs setting up stays on screen for as long as the tab is open.
  const [setup, setSetup] = createSignal(false);
  const store = createModels();
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<({ target: Target } & Failure) | null>(null);
  const [keyNote, setKeyNote] = createSignal<{ step: Step; text: string } | null>(null);
  // The endpoints whose model list was requested, so a save that keeps one does not read the keychain again.
  const listedFor: Record<Step, string> = { summary: "", speech: "" };

  const setList = (step: Step, list: List) => setLists((current) => ({ ...current, [step]: list }));

  // Only a saved URL is queried, so a stored key never goes to an address typed but not saved.
  // A failure keeps the compiled-in list and shows its text next to it, not as a panel error.
  const loadModels = async (step: Step, url: string) => {
    try {
      const ids = await listAiModels(step === "speech");
      // A reply that lands after another provider was saved is not that provider's list.
      if (url === saved()[step].url) setList(step, { ids, note: null });
    } catch (failure) {
      setList(step, { ids: [], note: errorMessage(failure) });
    }
  };

  const show = (settings: AiSettingsDto) => {
    const next: Record<Step, Endpoint> = {
      summary: { url: settings.base_url ?? "", model: settings.model ?? "", keyStored: settings.key_stored },
      speech: { url: settings.stt_base_url ?? "", model: settings.stt_model ?? "", keyStored: settings.stt_key_stored },
    };
    setEngines({
      speech_engine: settings.speech_engine,
      summary_engine: settings.summary_engine,
      summary_language: settings.summary_language,
    });
    setStrict(settings.local_strict);
    const before = saved();
    setSaved(next);
    if (!next.summary.url || !next.summary.keyStored) setSetup(true);
    // The speech list is only asked for once cloud transcription is the choice.
    const wanted = { summary: true, speech: settings.speech_engine === "cloud" && !settings.local_strict };
    for (const step of ["summary", "speech"] as const) {
      const { url, keyStored } = next[step];
      // The live list belongs to one endpoint and needs its stored key.
      if (url !== before[step].url || !keyStored) {
        setList(step, NO_LIST);
        listedFor[step] = "";
      }
      if (wanted[step] && keyStored && url && listedFor[step] !== url) {
        listedFor[step] = url;
        void loadModels(step, url);
      }
    }
  };

  const load = () =>
    getAiSettings()
      .then((settings) => {
        show(settings);
        setError(null);
        setLoaded(true);
      })
      .catch((failure) => setError({ target: "load", message: t().failures.ai, details: errorMessage(failure) }));

  onSettled(() => {
    void load();
  });

  const run = async (action: () => Promise<AiSettingsDto>, target: Target) => {
    setBusy(true);
    setKeyNote(null);
    try {
      show(await action());
      setError(null);
      return true;
    } catch (failure) {
      setError({ target, ...worded(errorMessage(failure)) });
      return false;
    } finally {
      setBusy(false);
    }
  };

  const commit = (step: Step, url: string, model: string) => {
    const endpoint = { url, model };
    void run(
      () => setAiSettings(engines(), step === "summary" ? endpoint : null, step === "speech" ? endpoint : null),
      step === "summary" ? "provider" : "speechProvider",
    );
  };

  const pickEngines = (patch: Partial<AiEngines>) =>
    void run(() => setAiSettings({ ...engines(), ...patch }, null, null), patch.speech_engine ? "speech" : "summary");

  const picked = (current: string, change: (value: string) => void) => (value: string | null) =>
    value !== null && value !== current && change(value);

  const failure = (target: Target) => {
    const current = error();
    return current?.target === target ? current : undefined;
  };

  const Problem = (problem: { target: Target }) => (
    <Show when={failure(problem.target)}>
      {(current) => (
        <FieldError failure={current()} onRetry={problem.target === "load" ? () => void load() : undefined} />
      )}
    </Show>
  );

  const provider = (step: Step) => providerLabel(saved()[step].url) ?? "";
  /** A provider with a key, or a server on this Mac, which needs none. */
  const ready = (step: Step) => saved()[step].keyStored || onThisMac(saved()[step].url);

  // Where the call's audio goes, said next to the choice before and after it is made.
  const speechLine = () => {
    if (strict()) return t().ai.strictBlocks;
    const { url } = saved().speech;
    const chosen = engines().speech_engine === "cloud";
    if (!url) return chosen ? t().ai.speechNoProvider : t().ai.speechPickAfter;
    if (onThisMac(url)) return t().ai.speechOnThisMac;
    if (!chosen) return t().ai.audioWouldGoTo(provider("speech"));
    return ready("speech") ? t().ai.audioGoesTo(provider("speech")) : t().ai.speechNoKey(provider("speech"));
  };
  // What leaves this Mac with these settings, said where the summary is chosen.
  const summaryLine = () => {
    const { audio, text } = sent({
      ...engines(),
      local_strict: strict(),
      base_url: saved().summary.url,
      model: saved().summary.model,
      stt_base_url: ready("speech") ? saved().speech.url : null,
      stt_model: saved().speech.model,
      key_stored: saved().summary.keyStored,
      stt_key_stored: saved().speech.keyStored,
    });
    if (audio && text) return t().ai.privacyBoth(provider("speech"), provider("summary"));
    if (audio) return t().ai.privacyAudio(provider("speech"));
    return text ? t().ai.privacyText(provider("summary")) : t().ai.privacyNone;
  };
  const summaryCloudDisabled = () => strict() || !saved().summary.url;
  const summaryCloudNote = () =>
    strict() ? t().ai.strictBlocks : !saved().summary.url ? t().ai.summaryCloudNeeds : undefined;

  // What the provider may do with what it is sent; nothing reaches it under Local Strict.
  const warning = (step: Step) => {
    const note = presets.find((p) => p.url === saved()[step].url)?.note;
    return !strict() && note && note !== "anthropicCompat" ? t().ai[note] : undefined;
  };
  const speechCloud = () => engines().speech_engine === "cloud";
  const summaryCloud = () => engines().summary_engine === "cloud";
  // Said once when both steps use the provider it is about.
  const summaryWarning = () => (speechCloud() && warning("speech") === warning("summary") ? undefined : warning("summary"));
  const retires = () => {
    const day = retirement(saved().speech.url, saved().speech.model);
    return day && new Date(day).toLocaleDateString(language(), { dateStyle: "long", timeZone: "UTC" });
  };
  // A preset's key is filed under the provider, so both steps read the same one.
  const keyShared = (other: string) =>
    saved().summary.url === saved().speech.url && presets.some((p) => p.url === saved().speech.url)
      ? t().ai.keyShared(other)
      : undefined;
  const sttModels = () => store.models().filter((model) => model.family === "stt");

  const providerRows = (step: Step, children?: JSX.Element) => {
    const transcription = step === "speech";
    const keyAction = async (action: () => Promise<AiSettingsDto>, done: string) => {
      const ok = await run(action, transcription ? "speechKey" : "key");
      if (ok) setKeyNote({ step, text: done });
      return ok;
    };
    return (
      <ProviderRows
        id={`ai-${step}`}
        speech={transcription}
        url={saved()[step].url}
        model={saved()[step].model}
        keyStored={saved()[step].keyStored}
        keyShared={keyShared(transcription ? t().ai.theSummary : t().ai.theTranscription)}
        busy={busy()}
        models={lists()[step].ids}
        modelsNote={lists()[step].note}
        error={failure(transcription ? "speechProvider" : "provider")}
        keyError={failure(transcription ? "speechKey" : "key")}
        keyNote={keyNote()?.step === step ? keyNote()?.text : null}
        onSave={(url, model) => commit(step, url, model)}
        onKey={(key) => keyAction(() => setAiKey(key, transcription), t().ai.keySaved)}
        onRemoveKey={() => keyAction(() => clearAiKey(transcription), t().ai.keyRemoved)}
      >
        {children}
      </ProviderRows>
    );
  };

  const summaryRows = () =>
    providerRows(
      "summary",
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
      </Show>,
    );

  return (
    <div class="set-page">
      <Problem target="load" />
      {/* No default in place of settings that could not be read: they say what leaves this Mac. */}
      <Show when={loaded()} fallback={<Show when={!failure("load")}><p role="status">{t().ai.loading}</p></Show>}>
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
          <Show when={speechCloud() && warning("speech")}>
            <Notice role="status">{warning("speech")}</Notice>
          </Show>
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
              title={saved().speech.url ? t().ai.speechBy(provider("speech")) : t().ai.speechCloud}
              disabled={strict()}
              note={speechLine()}
            >
              <Show when={speechCloud()}>
                <Show when={!strict() && timedByPassage(saved().speech.url, saved().speech.model)}>
                  <p class="set-help">{t().ai.timedByPassage}</p>
                </Show>
                <Show when={retires()}>
                  <p class="field-warning" role="status">
                    <Icon name="triangle-alert" size={14} />
                    {t().ai.modelRetires(retires()!)}
                  </p>
                </Show>
                {providerRows("speech")}
              </Show>
            </Choice>
            <Choice id="ai-speech-off" value="off" title={t().ai.speechOff} />
          </RadioGroup>
          <Problem target="speech" />
        </section>

        <section class="set-section" aria-labelledby="ai-summary-title">
          <h2 id="ai-summary-title">{t().ai.summaryTitle}</h2>
          <Show when={summaryWarning()}>
            <Notice role="status">{summaryWarning()}</Notice>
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
              title={saved().summary.url ? t().ai.summaryBy(provider("summary")) : t().ai.summaryCloud}
              disabled={summaryCloudDisabled()}
              note={summaryCloudNote()}
            >
              <Show when={summaryCloud() && saved().summary.url}>
                <p class="set-help">{summaryLine()}</p>
              </Show>
              <Show
                when={setup() || summaryCloud()}
                fallback={<Details label={t().ai.providerAndKey}>{summaryRows()}</Details>}
              >
                {summaryRows()}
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
