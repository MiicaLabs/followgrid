import { Button } from "@ui-sdk/solid/button";
import { createEffect, createSignal, For, Show } from "solid-js";
import type { ModelDto } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { t } from "../i18n";
import { errorMessage, getAiSettings, installModel, listModels } from "../ipc";
import { DownloadBar, modelSize, whyOf } from "./Models";

const DISMISSED_KEY = "followgrid.models-suggestion-dismissed";

// A webview that cannot read its storage counts as dismissed, so the banner never blocks or nags.
const dismissed = () => {
  try {
    return localStorage.getItem(DISMISSED_KEY) === "1";
  } catch {
    return true;
  }
};

/** The recommended transcription models that are not installed yet; search works without one. */
export const suggestedModels = (models: ModelDto[]): ModelDto[] =>
  models.filter((model) => model.recommended && !model.installed && model.family === "stt");

/**
 * Offers a transcription model while speech is set to this device and none is installed; downloads
 * start only when the user agrees. `shown` is whether the home screen is in view.
 */
export function ModelSuggestion(props: { shown: boolean }) {
  const [models, setModels] = createSignal<ModelDto[]>([]);
  const [local, setLocal] = createSignal(false);
  const [hidden, setHidden] = createSignal(dismissed());
  // Ids still to download, the one running first; empty while nothing is downloading.
  const [queue, setQueue] = createSignal<string[]>([]);
  // Ids offered in this run, kept on screen so each one can show it is ready.
  const [offered, setOffered] = createSignal<string[]>([]);
  const [received, setReceived] = createSignal(0);
  const [verifying, setVerifying] = createSignal(false);
  const [error, setError] = createSignal<string | null>(null);

  // A failed listing leaves the banner hidden; the Models tab shows the error.
  const refresh = () => listModels().then(setModels, () => undefined);

  // Read again each time the home screen shows: the engine may have changed in Settings.
  createEffect(
    () => props.shown && !hidden(),
    (show) => {
      if (!show) return;
      void refresh();
      getAiSettings().then(
        (settings) => setLocal(settings.speech_engine === "local"),
        () => setLocal(false),
      );
    },
  );

  const next = async (ids: string[]) => {
    setQueue(ids);
    setReceived(0);
    setVerifying(false);
    if (ids[0] === undefined) return;
    try {
      await installModel(ids[0]);
    } catch (failure) {
      setQueue([]);
      setError(errorMessage(failure));
    }
  };

  // A failed or stopped install ends the queue; the next one starts only after an install succeeds.
  useDaemonEvents((event) => {
    if (event.type !== "model_progress") return;
    const [head, ...rest] = queue();
    if (event.state === "downloading") {
      if (event.id === head) setReceived(event.done);
      return;
    }
    if (event.state === "verifying") {
      if (event.id === head) setVerifying(true);
      return;
    }
    void refresh();
    if (event.id !== head) return;
    if (event.state === "installed") {
      void next(rest);
      return;
    }
    setQueue([]);
    if (event.state === "failed") setError(event.error ?? t().errors.unexpected);
  });

  const rows = () => (offered().length > 0 ? models().filter((model) => offered().includes(model.id)) : suggestedModels(models()));
  const missing = () => suggestedModels(models());
  const running = () => queue().length > 0;
  const finished = () => offered().length > 0 && !running() && rows().every((model) => model.installed);
  const needed = () =>
    local() && !models().some((model) => model.family === "stt" && model.installed) && rows().length > 0;

  const share = (model: ModelDto) => {
    if (model.installed) return 100;
    if (model.id !== queue()[0]) return 0;
    return Math.min(100, Math.floor((received() / Math.max(1, model.size_bytes)) * 100));
  };
  const totalBytes = () => rows().reduce((total, model) => total + model.size_bytes, 0);
  const doneBytes = () =>
    rows().reduce(
      (total, model) => total + (model.installed ? model.size_bytes : model.id === queue()[0] ? received() : 0),
      0,
    );
  const overall = () => Math.min(100, Math.floor((doneBytes() / Math.max(1, totalBytes())) * 100));

  const download = () => {
    setError(null);
    setOffered(missing().map((model) => model.id));
    void next(missing().map((model) => model.id));
  };

  const dismiss = () => {
    try {
      localStorage.setItem(DISMISSED_KEY, "1");
    } catch {
      // The banner is hidden for this session; it may show again on the next launch.
    }
    setHidden(true);
  };

  const state = (model: ModelDto) => {
    if (model.installed) return "ready";
    if (model.id === queue()[0]) return "active";
    return queue().includes(model.id) ? "waiting" : "idle";
  };

  return (
    <Show when={!hidden() && (needed() || running() || finished())}>
      <aside class="model-suggestion" aria-labelledby="model-suggestion-title" data-finished={finished() ? "true" : undefined}>
        <h2 id="model-suggestion-title">{finished() ? t().suggestion.doneTitle : t().suggestion.title}</h2>
        <p class="hint">{finished() ? t().suggestion.doneBody : t().suggestion.lead(modelSize(totalBytes()))}</p>
        <ul class="suggestion-models">
          <For each={rows()}>
            {(model) => (
              <li class="suggestion-model" data-state={state(model)}>
                <div class="model-head">
                  <strong>{model.name}</strong>
                  <span class="model-badge" data-installed={model.installed ? "true" : undefined}>
                    {state(model) === "ready" ? t().suggestion.ready : t().models.groups[model.family as "stt" | "embeddings" | "llm"]}
                  </span>
                </div>
                <p>{whyOf(model)}</p>
                <p class="hint">
                  {modelSize(model.size_bytes)} · {t().models.ram(model.min_ram_gb)} · {model.license}
                </p>
                <Show when={state(model) === "active"}>
                  <DownloadBar percent={share(model)} label={t().models.progressOf(model.name)} waiting={verifying()} />
                  <p class="hint" role="status">
                    {verifying() ? t().models.verifying : t().models.downloading(share(model))}
                  </p>
                </Show>
                <Show when={state(model) === "waiting"}>
                  <p class="hint">{t().suggestion.waiting}</p>
                </Show>
              </li>
            )}
          </For>
        </ul>
        <Show when={running()}>
          <div class="suggestion-overall">
            <DownloadBar percent={overall()} label={t().suggestion.overall(modelSize(doneBytes()), modelSize(totalBytes()))} />
            <p class="hint" role="status">
              {t().suggestion.overall(modelSize(doneBytes()), modelSize(totalBytes()))} · {overall()} %
            </p>
          </div>
        </Show>
        <Show when={error()}>{(message) => <p role="alert">{t().models.failed(message())}</p>}</Show>
        <div class="model-actions">
          <Show
            when={!finished()}
            fallback={
              <Button data-variant="solid" onClick={dismiss}>
                {t().suggestion.close}
              </Button>
            }
          >
            <Button data-variant="solid" disabled={running()} onClick={download}>
              {t().suggestion.download}
            </Button>
            <Button disabled={running()} onClick={dismiss}>
              {t().suggestion.notNow}
            </Button>
          </Show>
        </div>
      </aside>
    </Show>
  );
}
