import { createSignal, Show, untrack } from "solid-js";
import { Input } from "../components/Field";
import { Icon } from "../components/Icon";
import { language, t } from "../i18n";
import { onThisMac } from "../rules/privacy";
import { isTextModel, presets, providerLabel, retirement, speechPresets, timedByPassage } from "../main/providers";
import { Details } from "../components/Details";
import { Select } from "../components/Select";
import { type Failure, FieldError, SettingRow } from "./SettingRow";

const LOCAL = "local";
const OFF = "off";
const CUSTOM = "custom";
/** The model entry that opens a field for an id the list does not have. */
const OTHER = "__other";

export type Endpoint = { url: string; model: string; keyStored: boolean };

/** Who does a step and with which model, as rows. A choice is saved at once, a typed address once it is complete. */
export function StepRows(props: {
  /** Prefixes the DOM ids. */
  id: string;
  /** The transcription, which this Mac can also do; the summary otherwise. */
  speech?: boolean;
  engine: string;
  saved: Endpoint;
  strict: boolean;
  busy: boolean;
  /** The provider's live model list, and why it could not be read. */
  models: string[];
  modelsNote: string | null;
  error?: Failure;
  onEngine: (engine: string) => void;
  /** Uses this provider and model for the step; says whether they were saved. */
  onEndpoint: (url: string, model: string) => Promise<boolean>;
}) {
  const list = untrack(() => (props.speech ? speechPresets : presets));
  /** What is being typed: a provider's address and model, or a model id its list lacks. */
  const [draft, setDraft] = createSignal<{ custom: boolean; url: string; model: string } | null>(null);

  const shown = () => draft() ?? props.saved;
  const cloud = () => draft() !== null || props.engine === "cloud";
  const preset = () => (cloud() && !draft()?.custom ? list.find((p) => p.url === shown().url) : undefined);
  const custom = () => cloud() && !preset() && (draft() !== null || props.saved.url !== "");
  const who = () => (custom() ? CUSTOM : cloud() ? (preset()?.id ?? "") : props.engine);
  const provider = () => providerLabel(props.saved.url) ?? "";

  const people = () => [
    ...(props.speech ? [{ value: LOCAL, label: t().ai.thisMac, note: t().ai.nothingSent }] : []),
    ...list.map((p, i) => ({
      value: p.id,
      label: providerLabel(p.url)!,
      note: p.eu ? t().ai.europe : t().ai.unitedStates,
      first: i === 0 && props.speech,
      disabled: props.strict,
    })),
    { value: CUSTOM, label: t().ai.custom, note: t().ai.customNote, disabled: props.strict },
    { value: OFF, label: t().ai.nobody, note: props.speech ? t().ai.noTranscript : t().ai.noSummary, first: true },
  ];

  const pick = (id: string) => {
    if (id === who()) return;
    setDraft(null);
    const { url, model } = props.saved;
    if (id === LOCAL || id === OFF) return props.onEngine(id);
    const next = list.find((p) => p.id === id);
    if (next) return void props.onEndpoint(next.url, next.url === url ? model : next.model);
    if (url && !list.some((p) => p.url === url)) return void props.onEndpoint(url, model);
    setDraft({ custom: true, url: "", model: "" });
  };

  const saveTyped = async () => {
    const typed = draft();
    if (props.busy || !typed?.url || !typed.model) return;
    if (await props.onEndpoint(typed.url, typed.model)) setDraft(null);
  };

  const models = () => {
    const p = preset();
    // The daemon already kept the transcription's list to models that transcribe.
    const live = props.speech ? props.models : props.models.filter(isTextModel);
    // The saved model stays listed even when it does not suit, so the warning has something to point at.
    const ids = new Set([...(p ? (p.models ?? [p.model]) : []), ...live, ...(props.saved.model ? [props.saved.model] : [])]);
    return [
      ...[...ids].map((id) => ({ value: id, label: id, note: id === p?.model ? t().ai.recommended : undefined })),
      { value: OTHER, label: t().ai.otherModel, first: true },
    ];
  };

  // Where the call goes, said next to the choice that sends it there.
  const line = () => {
    if (draft()?.custom) return t().ai.customPending;
    if (!cloud()) return props.engine === LOCAL ? t().ai.speechLocalHelp : props.speech ? t().ai.speechOffHelp : t().ai.summaryOffHelp;
    if (!props.saved.url) return t().ai.speechNoProvider;
    if (onThisMac(props.saved.url)) return t().ai.serverOnThisMac;
    if (props.strict) return t().ai.strictBlocks;
    if (!props.saved.keyStored) return t().ai.needsKey(provider());
    return props.speech ? t().ai.audioGoesTo(provider()) : t().ai.textGoesTo(provider());
  };

  const retires = () => {
    const day = props.speech && retirement(props.saved.url, props.saved.model);
    return day ? new Date(day).toLocaleDateString(language(), { dateStyle: "long", timeZone: "UTC" }) : undefined;
  };
  const warning = () =>
    retires() ? t().ai.modelRetires(retires()!) : !props.speech && props.saved.model && !isTextModel(props.saved.model) ? t().ai.notTextModel : undefined;

  const errorId = () => (props.error ? `${props.id}-error` : undefined);

  const typed = (name: "url" | "model", rowId: string, label: string, help?: string) => (
    <SettingRow id={`${props.id}-${rowId}`} label={label} help={help}>
      <Input
        type="text"
        value={shown()[name]}
        disabled={props.busy}
        aria-labelledby={`${props.id}-${rowId}`}
        aria-invalid={props.error ? "true" : undefined}
        aria-describedby={errorId()}
        onValueChange={(value: string) =>
          setDraft((current) => ({ custom: custom(), url: shown().url, model: shown().model, ...current, [name]: value }))
        }
        onBlur={() => void saveTyped()}
        onKeyDown={(event: KeyboardEvent) => event.key === "Enter" && void saveTyped()}
      />
    </SettingRow>
  );

  return (
    <>
      <SettingRow
        id={`${props.id}-who`}
        label={props.speech ? t().ai.speechWho : t().ai.summaryWho}
        help={<span role="status">{line()}</span>}
        below={<Show when={props.error}>{(error) => <FieldError id={errorId()} failure={error()} />}</Show>}
      >
        <Select
          value={who()}
          items={people()}
          disabled={props.busy}
          placeholder={t().ai.pickProvider}
          labelledBy={`${props.id}-who`}
          describedBy={`${props.id}-who-help`}
          onChange={pick}
        />
      </SettingRow>
      <Show when={custom()}>
        {typed("url", "url", t().ai.baseUrl, t().ai.urlHelp)}
        {typed("model", "model-id", t().ai.modelId)}
      </Show>
      <Show when={preset()}>
        <SettingRow
          id={`${props.id}-model`}
          label={t().ai.model}
          help={props.speech && timedByPassage(props.saved.url, props.saved.model) ? t().ai.timedByPassage : undefined}
          below={
            <>
              <Show when={warning()}>
                <p class="field-warning" role="status">
                  <Icon name="triangle-alert" size={14} />
                  {warning()}
                </p>
              </Show>
              <Show when={props.modelsNote}>
                <p class="set-help" role="status">
                  {t().ai.modelsFailed}
                </p>
                <Details label={t().problems.details}>
                  <code>{props.modelsNote}</code>
                </Details>
              </Show>
            </>
          }
        >
          <Select
            value={draft() ? OTHER : props.saved.model}
            items={models()}
            disabled={props.busy}
            labelledBy={`${props.id}-model`}
            onChange={(id) => {
              if (id === OTHER) return setDraft({ custom: false, url: props.saved.url, model: "" });
              setDraft(null);
              if (id !== props.saved.model) void props.onEndpoint(props.saved.url, id);
            }}
          />
        </SettingRow>
        <Show when={draft()}>{typed("model", "model-id", t().ai.modelId)}</Show>
      </Show>
    </>
  );
}
