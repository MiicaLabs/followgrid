import { Button } from "@ui-sdk/solid/button";
import { Input } from "@ui-sdk/solid/input";
import type { JSX } from "@solidjs/web";
import { createSignal, For, Show, untrack } from "solid-js";
import { Icon } from "../components/Icon";
import { t } from "../i18n";
import { isTextModel, presets } from "./providers";
import { Details, RowSelect, SettingRow } from "./SettingRow";

const providers = () => [...presets.map((p) => ({ value: p.id, label: p.name })), { value: "custom", label: t().ai.custom }];

/** A provider, its models and its key, as rows. It saves nothing itself; `id` prefixes its DOM ids. */
export function ProviderRows(props: {
  id: string;
  /** The saved endpoint and models. */
  url: string;
  model: string;
  stt: string;
  keyStored: boolean;
  busy: boolean;
  /** The provider's live model list, and why it could not be read. */
  models: string[];
  modelsNote: string | null;
  error?: string;
  keyError?: string;
  keyNote?: string | null;
  onSave: (url: string, model: string, stt: string) => void;
  onKey: (key: string) => Promise<boolean>;
  onRemoveKey: () => Promise<boolean>;
  children?: JSX.Element;
}) {
  // Drafts: each starts from what is saved, and again once that changes.
  const [presetId, setPresetId] = createSignal(() =>
    props.url ? (presets.find((p) => p.url === props.url)?.id ?? "custom") : "",
  );
  const [baseUrl, setBaseUrl] = createSignal(() => props.url);
  const [model, setModel] = createSignal(() => props.model);
  const [sttModel, setSttModel] = createSignal(() => props.stt);
  const [apiKey, setApiKey] = createSignal("");
  // The stored key is shown as a state; Replace opens the field for a new one.
  const [replacing, setReplacing] = createSignal(false);
  let keyInput: HTMLInputElement | undefined;
  let replaceButton: HTMLButtonElement | undefined;
  // The button that was used leaves the page, so the focus moves to what took its place.
  const focusSoon = (element: () => HTMLElement | undefined) => requestAnimationFrame(() => element()?.focus());

  const preset = () => presets.find((p) => p.id === presetId());

  const pickProvider = (id: string) => {
    if (id === presetId()) return;
    const p = presets.find((item) => item.id === id);
    if (p) return void props.onSave(p.url, p.model, p.stt);
    // Custom starts empty and is saved once its URL and model are filled in.
    setPresetId(id);
    setBaseUrl("");
    setModel("");
    setSttModel("");
  };

  const commitTyped = () => {
    const same = baseUrl() === props.url && model() === props.model && sttModel() === props.stt;
    if (props.busy || same || !baseUrl() || !model()) return;
    props.onSave(baseUrl(), model(), sttModel());
  };

  const saveKey = async (event: SubmitEvent) => {
    event.preventDefault();
    if (!(await props.onKey(apiKey()))) return;
    setApiKey("");
    setReplacing(false);
    focusSoon(() => replaceButton);
  };

  const modelItems = () => {
    const p = preset();
    // The saved model stays listed even when it cannot write text, so the warning has something to point at.
    const ids = new Set([...(p ? (p.models ?? [p.model]) : []), ...props.models.filter(isTextModel), ...(model() ? [model()] : [])]);
    return [...ids].map((id) => ({ value: id, label: id }));
  };

  // Once a preset is set up, the choice above names it, so its list folds away. Read once: nothing moves under the focus.
  const folded = untrack(() => props.keyStored && presets.some((p) => p.url === props.url));

  const providerRow = () => (
    <SettingRow id={`${props.id}-provider`} label={t().ai.provider}>
      <RowSelect
        value={presetId()}
        items={providers()}
        disabled={props.busy}
        placeholder={t().ai.pickProvider}
        labelledBy={`${props.id}-provider`}
        onChange={pickProvider}
      />
    </SettingRow>
  );

  // The key is stored for the saved endpoint, so it waits for an unsaved Custom URL.
  const keyLocked = () => baseUrl() !== props.url;
  const invalid = () => (props.error ? "true" : undefined);
  const describedBy = () => (props.error ? `${props.id}-error` : undefined);

  const typed = (name: "url" | "model" | "stt", label: string, value: () => string, set: (value: string) => void, help?: string) => (
    <SettingRow id={`${props.id}-${name}`} label={label} help={help}>
      <Input
        type="text"
        value={value()}
        list={name === "url" ? undefined : `${props.id}-models`}
        disabled={props.busy}
        aria-labelledby={`${props.id}-${name}`}
        aria-invalid={invalid()}
        aria-describedby={describedBy()}
        onValueChange={set}
        onBlur={commitTyped}
        onKeyDown={(event: KeyboardEvent) => event.key === "Enter" && commitTyped()}
      />
    </SettingRow>
  );

  return (
    <div class="set-sub">
      <Show when={props.model && !isTextModel(props.model)}>
        <p class="field-warning" role="status">
          <Icon name="triangle-alert" size={14} />
          {t().ai.notTextModel}
        </p>
      </Show>
      <Show when={props.error}>
        <p id={`${props.id}-error`} class="field-error" role="alert">
          <Icon name="circle-alert" size={14} />
          {props.error}
        </p>
      </Show>
      <Show when={!folded}>{providerRow()}</Show>
      <Show when={presetId() === "custom"}>
        {typed("url", t().ai.baseUrl, baseUrl, setBaseUrl, t().ai.urlHelp)}
        {typed("model", t().ai.model, model, setModel)}
      </Show>
      <Show when={props.url}>
        <SettingRow
          id={`${props.id}-key`}
          label={t().ai.apiKey}
          help={props.keyStored && !replacing() ? undefined : keyLocked() ? t().ai.keyLocked : t().ai.noKey}
          below={
            <Show when={props.keyError}>
              <p id={`${props.id}-key-error`} class="field-error" role="alert">
                <Icon name="circle-alert" size={14} />
                {props.keyError}
              </p>
            </Show>
          }
        >
          <span class="set-saved" role="status">
            {props.keyNote}
          </span>
          <Show
            when={props.keyStored && !replacing()}
            fallback={
              <form class="set-control" onSubmit={saveKey}>
                <Input
                  ref={(element: HTMLInputElement) => (keyInput = element)}
                  type="password"
                  autocomplete="off"
                  value={apiKey()}
                  disabled={keyLocked() || props.busy}
                  aria-labelledby={`${props.id}-key`}
                  aria-invalid={props.keyError ? "true" : undefined}
                  aria-describedby={
                    props.keyError ? `${props.id}-key-help ${props.id}-key-error` : `${props.id}-key-help`
                  }
                  onValueChange={setApiKey}
                />
                <Button type="submit" disabled={keyLocked() || props.busy}>
                  {t().ai.saveKey}
                </Button>
                <Show when={props.keyStored}>
                  <Button
                    type="button"
                    data-variant="ghost"
                    onClick={() => {
                      setReplacing(false);
                      setApiKey("");
                      focusSoon(() => replaceButton);
                    }}
                  >
                    {t().ai.cancelKey}
                  </Button>
                </Show>
              </form>
            }
          >
            <span class="set-key">
              <Icon name="lock" size={14} />
              {t().ai.keyInKeychain}
            </span>
            <Button
              ref={(element: HTMLButtonElement) => (replaceButton = element)}
              type="button"
              data-variant="ghost"
              data-size="sm"
              disabled={props.busy}
              onClick={() => {
                setReplacing(true);
                focusSoon(() => keyInput);
              }}
            >
              {t().ai.replaceKey}
            </Button>
            <Button
              type="button"
              data-variant="ghost"
              data-size="sm"
              disabled={props.busy}
              onClick={async () => {
                if (await props.onRemoveKey()) focusSoon(() => keyInput);
              }}
            >
              {t().ai.removeKey}
            </Button>
          </Show>
        </SettingRow>
      </Show>
      {props.children}
      <Show when={presetId()}>
        <Details open={props.modelsNote !== null}>
          <Show when={folded}>{providerRow()}</Show>
          <Show when={preset()}>
            <SettingRow id={`${props.id}-model`} label={t().ai.model}>
              <RowSelect
                value={props.model}
                items={modelItems()}
                disabled={props.busy}
                invalid={!!props.error}
                describedBy={describedBy()}
                labelledBy={`${props.id}-model`}
                onChange={(value) => props.onSave(props.url, value, props.stt)}
              />
            </SettingRow>
          </Show>
          <Show when={presetId() === "custom" || preset()?.stt}>{typed("stt", t().ai.sttModel, sttModel, setSttModel)}</Show>
          <datalist id={`${props.id}-models`}>
            <For each={props.models}>{(id) => <option value={id} />}</For>
          </datalist>
          <Show when={preset()}>
            {(p) => (
              <>
                <p>
                  {p().eu ? t().ai.regionEu : t().ai.regionUs}. {t().ai.checked(p().checked ?? "2026-11")}
                </p>
                <Show when={p().note === "anthropicCompat"}>
                  <p>{t().ai.anthropicCompat}</p>
                </Show>
              </>
            )}
          </Show>
          <Show when={props.modelsNote}>
            <p>{t().ai.modelsFailed}</p>
            <Details label={t().problems.details}>
              <code>{props.modelsNote}</code>
            </Details>
          </Show>
        </Details>
      </Show>
    </div>
  );
}
