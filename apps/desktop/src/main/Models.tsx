import { t, language } from "../i18n";
import { confirm } from "@ui-sdk/solid/alert-dialog";
import { Button } from "@ui-sdk/solid/button";
import { createSignal, For, onSettled, Show } from "solid-js";
import type { ModelDto, ModelStateDto } from "@followgrid/protocol-ts";
import { Icon } from "../components/Icon";
import { useDaemonEvents } from "../events";
import { cancelModel, deleteModel, errorMessage, installModel, listModels } from "../ipc";

/** Where a running download stands, from the last `model_progress` event. */
interface Live {
  done: number;
  total: number;
  state: ModelStateDto;
}

export const modelSize = (bytes: number) =>
  bytes >= 1e9
    ? `${(bytes / 1e9).toLocaleString(language(), { maximumFractionDigits: 1 })} ${t().models.gb}`
    : `${Math.round(bytes / 1e6)} ${t().models.mb}`;

/** Why a model is worth downloading, in plain words. */
export const whyOf = (model: ModelDto) => t().models.why[model.family as "stt" | "embeddings" | "llm"];

/** A full-width progress bar; `waiting` shimmers while the size of the work is not known yet. */
export function DownloadBar(props: { percent: number; label: string; waiting?: boolean }) {
  return (
    <div
      class="download-bar"
      role="progressbar"
      aria-label={props.label}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={props.percent}
      data-waiting={props.waiting ? "true" : undefined}
    >
      <span style={{ width: `${props.percent}%` }} />
    </div>
  );
}

/** The models on this computer, their downloads in progress and what can be done with each; one store serves every card. */
export function createModels() {
  const [loaded, setLoaded] = createSignal(false);
  const [models, setModels] = createSignal<ModelDto[]>([]);
  const [live, setLive] = createSignal<Record<string, Live>>({});
  const [failures, setFailures] = createSignal<Record<string, string>>({});
  const [error, setError] = createSignal<string | null>(null);

  const refresh = async () => {
    try {
      setModels(await listModels());
      setError(null);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  onSettled(() => {
    void refresh().finally(() => setLoaded(true));
  });

  useDaemonEvents((event) => {
    if (event.type !== "model_progress") return;
    const { id, done, total, state } = event;
    if (state === "downloading" || state === "verifying") {
      setLive((all) => ({ ...all, [id]: { done, total, state } }));
      return;
    }
    setLive(({ [id]: _ended, ...rest }) => rest);
    setFailures(({ [id]: _previous, ...rest }) => (state === "failed" ? { ...rest, [id]: event.error ?? t().errors.unexpected } : rest));
    void refresh();
  });

  const busy = (model: ModelDto) => model.installing || live()[model.id] !== undefined;
  const anyBusy = () => models().some(busy);
  const received = (model: ModelDto) => live()[model.id]?.done ?? model.downloaded_bytes;
  const percent = (model: ModelDto) => Math.min(100, Math.floor((received(model) / Math.max(1, model.size_bytes)) * 100));

  const act = async (action: () => Promise<void>) => {
    try {
      await action();
      setError(null);
    } catch (failure) {
      setError(errorMessage(failure));
    }
    await refresh();
  };

  const install = (model: ModelDto) => {
    setFailures(({ [model.id]: _cleared, ...rest }) => rest);
    return act(() => installModel(model.id));
  };

  const remove = async (model: ModelDto) => {
    const yes = await confirm({
      title: t().models.deleteTitle(model.name),
      description: t().models.deleteDescription,
      confirmLabel: t().models.deleteConfirm,
      cancelLabel: t().models.cancel,
    });
    if (yes) await act(() => deleteModel(model.id));
  };

  return {
    loaded,
    models,
    live,
    failures,
    error,
    busy,
    anyBusy,
    percent,
    install,
    remove,
    stop: (model: ModelDto) => act(() => cancelModel(model.id)),
  };
}

export type ModelsStore = ReturnType<typeof createModels>;

/** The models of one family as compact cards: name and badges, then what to do with each. */
export function ModelCards(props: { store: ModelsStore; family: ModelDto["family"]; optional?: boolean }) {
  const { store } = props;
  const status = (model: ModelDto) =>
    store.live()[model.id]?.state === "verifying" ? t().models.verifying : t().models.downloading(store.percent(model));
  return (
    <Show when={store.loaded()} fallback={<p role="status">{t().models.loading}</p>}>
      <ul class="model-cards">
        <For each={store.models().filter((model) => model.family === props.family)}>
          {(model) => (
            <li class="model-card">
              <div class="model-main">
                <div class="model-head">
                  <strong>{model.name}</strong>
                  <Show when={props.optional && !model.installed}>
                    <span class="model-badge">{t().models.optional}</span>
                  </Show>
                  <Show when={model.installed}>
                    <span class="model-size">{modelSize(model.size_bytes)}</span>
                  </Show>
                </div>
                <Show when={model.installed || model.recommended}>
                  <div class="model-badges">
                    <Show when={model.installed}>
                      <span class="model-badge" data-installed="true">
                        <Icon name="check" size={12} />
                        {t().models.installed}
                      </span>
                    </Show>
                    <Show when={model.recommended}>
                      <span class="model-badge">{t().models.recommended}</span>
                    </Show>
                    <Show when={model.installed}>
                      <Button
                        type="button"
                        class="model-remove"
                        data-variant="ghost"
                        data-size="sm"
                        aria-label={`${t().models.remove} ${model.name}`}
                        onClick={() => void store.remove(model)}
                      >
                        {t().models.remove}
                      </Button>
                    </Show>
                  </div>
                </Show>
                <Show when={!model.installed}>
                  <p class="hint">
                    {modelSize(model.size_bytes)} · {t().models.fromApp}
                  </p>
                </Show>
                <Show when={store.busy(model)}>
                  <DownloadBar
                    percent={store.percent(model)}
                    label={t().models.progressOf(model.name)}
                    waiting={store.live()[model.id]?.state === "verifying"}
                  />
                  <p class="hint" role="status">
                    {status(model)}
                  </p>
                </Show>
                <Show when={model.load_failed}>
                  <p role="alert">{t().models.loadFailed}</p>
                </Show>
                <Show when={!store.busy(model) && !model.installed && model.downloaded_bytes > 0}>
                  <p class="hint">{t().models.kept(modelSize(model.downloaded_bytes))}</p>
                </Show>
                <Show when={store.failures()[model.id]}>{(message) => <p role="alert">{t().models.failed(message())}</p>}</Show>
              </div>
              <div class="model-actions">
                <Show when={!store.busy(model) && !model.installed}>
                  <Button
                    type="button"
                    aria-label={`${model.downloaded_bytes > 0 ? t().models.resume : t().models.download} ${model.name}`}
                    disabled={store.anyBusy()}
                    onClick={() => void store.install(model)}
                  >
                    <Icon name="download" />
                    {model.downloaded_bytes > 0 ? t().models.resume : t().models.download}
                  </Button>
                </Show>
                <Show when={store.busy(model)}>
                  <Button
                    type="button"
                    aria-label={`${t().models.stop} ${model.name}`}
                    disabled={store.live()[model.id]?.state === "verifying"}
                    onClick={() => void store.stop(model)}
                  >
                    {t().models.stop}
                  </Button>
                </Show>
              </div>
            </li>
          )}
        </For>
      </ul>
      <Show when={store.error()}>{(message) => <p role="alert">{message()}</p>}</Show>
    </Show>
  );
}
