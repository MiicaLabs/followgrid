import { createSignal, For, onSettled, Show } from "solid-js";
import type { AiSettingsDto } from "@followgrid/protocol-ts";
import { Switch } from "../components/Switch";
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
import { settingsProblem } from "../rules/problems";
import { DataPath } from "./DataPath";
import { KeyRow } from "./KeyRow";
import { createModels, ModelRows } from "./Models";
import { presets, providerLabel } from "../main/providers";
import { Select } from "../components/Select";
import { type Failure, FieldError, HELP, PAGE, Rows, Section, SettingRow } from "./SettingRow";
import { type Endpoint, StepRows } from "./StepRows";

const languages = () => [
  { value: "auto", label: t().ai.languageAuto },
  { value: "fr", label: "Français" },
  { value: "en", label: "English" },
];

/** The two steps that may use a provider, each with its own. */
type Step = "summary" | "speech";
const STEPS: Step[] = ["speech", "summary"];

/** Where a failure shows. */
type Target = "load" | "strict" | Step | `key:${string}`;

/** A provider's live model list, and why it could not be read. */
type List = { ids: string[]; note: string | null };

const NO_LIST: List = { ids: [], note: null };

/** The daemon's English refusal of a saved value or key, in the app's language. */
function worded(message: string): Failure {
  const errors = t().ai.errors;
  const known = settingsProblem(message);
  return known ? { message: errors[known], details: null } : { message: errors.other, details: message };
}

/** Local Strict, who does each step and with which model, then the keys they need. Choices save on change. */
export function AiSettings() {
  const [current, setCurrent] = createSignal<AiSettingsDto | null>(null);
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
  const store = createModels();
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<({ target: Target } & Failure) | null>(null);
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
    setCurrent(settings);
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
    // The speech list is only asked for once cloud transcription is the choice.
    const wanted = { summary: true, speech: settings.speech_engine === "cloud" && !settings.local_strict };
    for (const step of STEPS) {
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
      })
      .catch((failure) => setError({ target: "load", message: t().failures.ai, details: errorMessage(failure) }));

  onSettled(() => {
    void load();
  });

  const run = async (action: () => Promise<AiSettingsDto>, target: Target) => {
    setBusy(true);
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

  const saveEndpoint = (step: Step, url: string, model: string) =>
    run(
      () =>
        setAiSettings(
          { ...engines(), [`${step}_engine`]: "cloud" },
          step === "summary" ? { url, model } : null,
          step === "speech" ? { url, model } : null,
        ),
      step,
    );

  const pickEngines = (patch: Partial<AiEngines>, step: Step) =>
    void run(() => setAiSettings({ ...engines(), ...patch }, null, null), step);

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

  const uses = (step: Step) => engines()[`${step}_engine`] === "cloud";
  const presetOf = (step: Step) => presets.find((p) => p.url === saved()[step].url);
  // A preset's key is filed under the provider, so both steps read the same one; two custom servers each have theirs.
  const keyId = (step: Step) => presetOf(step)?.id ?? `custom-${step}`;
  const stepsOf = (id: string) => STEPS.filter((step) => saved()[step].url && keyId(step) === id);
  // A stored key stays listed once nothing uses it, so it can still be removed.
  const keyIds = () => [
    ...new Set(STEPS.filter((step) => saved()[step].url && (uses(step) || saved()[step].keyStored)).map(keyId)),
  ];

  const Key = (key: { id: string }) => {
    const step = () => stepsOf(key.id)[0] ?? "summary";
    const used = () => stepsOf(key.id).filter(uses);
    const target = `key:${key.id}` as const;
    const note = () => presetOf(step())?.note;
    return (
      <KeyRow
        id={`ai-key-${key.id}`}
        provider={providerLabel(saved()[step()].url) ?? ""}
        use={
          used().length === 2 ? t().ai.keyForBoth : used()[0] === "speech" ? t().ai.keyForSpeech : used()[0] ? t().ai.keyForSummary : t().ai.keyUnused
        }
        // Nothing reaches a provider no step uses, or any of them under Local Strict.
        warning={used().length > 0 && !strict() && note() ? t().ai[note()!] : undefined}
        stored={saved()[step()].keyStored}
        busy={busy()}
        error={failure(target)}
        onSave={(value) => run(() => setAiKey(value, step() === "speech"), target)}
        onRemove={() => run(() => clearAiKey(step() === "speech"), target)}
      />
    );
  };

  const Who = (row: { step: Step }) => (
    <StepRows
      id={`ai-${row.step}`}
      speech={row.step === "speech"}
      engine={engines()[`${row.step}_engine`]}
      saved={saved()[row.step]}
      strict={strict()}
      busy={busy()}
      models={lists()[row.step].ids}
      modelsNote={lists()[row.step].note}
      error={failure(row.step)}
      onEngine={(engine) => pickEngines({ [`${row.step}_engine`]: engine }, row.step)}
      onEndpoint={(url, model) => saveEndpoint(row.step, url, model)}
    />
  );
  const downloading = () => store.models().some((model) => model.family === "stt" && store.busy(model));

  return (
    <div class={PAGE}>
      <Problem target="load" />
      {/* No default in place of settings that could not be read: they say what leaves this Mac. */}
      <Show when={current()} fallback={<Show when={!failure("load")}><p role="status">{t().ai.loading}</p></Show>}>
        <Section id="ai-path" title={t().ai.pathTitle}>
          <Show when={current()}>{(settings) => <DataPath settings={settings()} />}</Show>
          <Rows>
            <SettingRow
              id="ai-strict-title"
              label={t().ai.strict}
              help={strict() ? t().ai.strictHelpOn : t().ai.strictHelpOff}
              below={
                <>
                  <Show when={strict()}>
                    <p class={HELP}>{t().ai.strictMore}</p>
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
               />
            </SettingRow>
          </Rows>
        </Section>

        <Section id="ai-speech-title" title={t().ai.speechTitle}>
          <Rows>
            <Who step="speech" />
            <Show when={engines().speech_engine === "local" || downloading()}>
              <ModelRows store={store} family="stt" />
            </Show>
          </Rows>
        </Section>

        <Section id="ai-summary-title" title={t().ai.summaryTitle}>
          <Rows>
            <Who step="summary" />
            <Show when={uses("summary")}>
              <SettingRow id="ai-language" label={t().ai.summaryLanguage}>
                <Select
                  value={engines().summary_language}
                  items={languages()}
                  disabled={busy()}
                  labelledBy="ai-language"
                  onChange={(value) => pickEngines({ summary_language: value as AiEngines["summary_language"] }, "summary")}
                />
              </SettingRow>
            </Show>
          </Rows>
        </Section>

        <Show when={keyIds().length > 0}>
          <Section id="ai-keys-title" title={t().ai.keysTitle}>
            <Rows>
              <For each={keyIds()}>{(id) => <Key id={id} />}</For>
            </Rows>
          </Section>
        </Show>

        <Section id="ai-search-title" title={t().ai.semanticTitle}>
          <Rows>
            <ModelRows store={store} family="embeddings" help={t().ai.semanticHint} />
          </Rows>
        </Section>
      </Show>
    </div>
  );
}
