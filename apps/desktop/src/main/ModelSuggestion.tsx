import { Button } from "@ui-sdk/solid/button";
import { createSignal, onSettled, Show } from "solid-js";
import type { ModelDto } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { t } from "../i18n";
import { errorMessage, installModel, listModels } from "../ipc";
import { modelSize } from "./Models";

const DISMISSED_KEY = "followgrid.models-suggestion-dismissed";

// A webview that cannot read its storage counts as dismissed, so the banner never blocks or nags.
const dismissed = () => {
  try {
    return localStorage.getItem(DISMISSED_KEY) === "1";
  } catch {
    return true;
  }
};

/** The recommended transcription and search models that are not installed yet. */
export const suggestedModels = (models: ModelDto[]): ModelDto[] =>
  models.filter(
    (model) => model.recommended && !model.installed && (model.family === "stt" || model.family === "embeddings"),
  );

/** Offers the recommended models on a first launch; downloads start only when the user agrees. */
export function ModelSuggestion() {
  const [models, setModels] = createSignal<ModelDto[]>([]);
  const [hidden, setHidden] = createSignal(dismissed());
  // Ids still to download, the one running first; empty while nothing is downloading.
  const [queue, setQueue] = createSignal<string[]>([]);
  const [percent, setPercent] = createSignal(0);
  const [error, setError] = createSignal<string | null>(null);

  // A failed listing leaves the banner hidden; the Models tab shows the error.
  const refresh = () => listModels().then(setModels, () => undefined);

  onSettled(() => {
    if (!hidden()) void refresh();
  });

  const next = async (ids: string[]) => {
    setQueue(ids);
    setPercent(0);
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
      if (event.id === head) setPercent(Math.floor((event.done / Math.max(1, event.total)) * 100));
      return;
    }
    if (event.state === "verifying") return;
    void refresh();
    if (event.id !== head) return;
    if (event.state === "installed") {
      void next(rest);
      return;
    }
    setQueue([]);
    if (event.state === "failed") setError(event.error ?? t().errors.unexpected);
  });

  const missing = () => suggestedModels(models());
  const running = () => queue().length > 0;
  const current = () => models().find((model) => model.id === queue()[0]);

  const download = () => {
    setError(null);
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

  return (
    <Show when={!hidden() && missing().length > 0}>
      <aside class="model-suggestion" aria-labelledby="model-suggestion-title">
        <h2 id="model-suggestion-title">{t().suggestion.title}</h2>
        <p class="hint">
          {t().suggestion.body(
            missing()
              .map((model) => model.name)
              .join(", "),
            modelSize(missing().reduce((total, model) => total + model.size_bytes, 0)),
          )}
        </p>
        <Show when={running() && current()}>
          {(model) => (
            <>
              <progress value={percent()} max="100" aria-label={t().models.progressOf(model().name)} />
              <p class="hint" role="status">
                {model().name} · {t().models.downloading(percent())}
              </p>
            </>
          )}
        </Show>
        <Show when={error()}>{(message) => <p role="alert">{t().models.failed(message())}</p>}</Show>
        <div class="model-actions">
          <Button data-variant="solid" disabled={running()} onClick={download}>
            {t().suggestion.download}
          </Button>
          <Button disabled={running()} onClick={dismiss}>
            {t().suggestion.notNow}
          </Button>
        </div>
      </aside>
    </Show>
  );
}
