import { t, language } from "../i18n";
import { confirm } from "@ui-sdk/solid/alert-dialog";
import { Button } from "@ui-sdk/solid/button";
import { createSignal, For, onSettled, Show } from "solid-js";
import type { ModelDto, ModelStateDto } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { cancelModel, deleteModel, errorMessage, installModel, listModels } from "../ipc";

/** Where a running download stands, from the last `model_progress` event. */
interface Live {
  done: number;
  total: number;
  state: ModelStateDto;
}

const allFamilies = ["stt", "embeddings", "llm"] as const;

type Family = (typeof allFamilies)[number];

export const modelSize = (bytes: number) =>
  bytes >= 1e9
    ? `${(bytes / 1e9).toLocaleString(language(), { maximumFractionDigits: 1 })} ${t().models.gb}`
    : `${Math.round(bytes / 1e6)} ${t().models.mb}`;

/** Why a model of this family is worth downloading, in plain words. */
export const whyOf = (model: ModelDto) => t().models.why[model.family as Family];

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

/** The models on this computer; `families` limits the groups shown and `title` replaces the heading. */
export function Models(props: { families?: readonly Family[]; title?: string }) {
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

  const status = (model: ModelDto) =>
    live()[model.id]?.state === "verifying" ? t().models.verifying : t().models.downloading(percent(model));

  return (
    <section class="models" aria-labelledby="models-title">
      <h2 id="models-title">{props.title ?? t().models.title}</h2>
      <Show when={loaded()} fallback={<p role="status">{t().models.loading}</p>}>
        <p class="hint">{t().models.intro}</p>
        <For each={props.families ?? allFamilies}>
          {(family) => (
            <Show when={models().some((m) => m.family === family)}>
              <div class="model-group">
                <h3 id={`models-${family}`}>{t().models.groups[family]}</h3>
                <Show when={family === "llm"}>
                  <p class="hint">{t().models.llmNote}</p>
                </Show>
                <ul aria-labelledby={`models-${family}`}>
                  <For each={models().filter((m) => m.family === family)}>
                    {(model) => (
                      <li class="model-row">
                        <div class="model-head">
                          <strong>{model.name}</strong>
                          <Show when={model.recommended}>
                            <span class="model-badge">{t().models.recommended}</span>
                          </Show>
                          <Show when={model.installed}>
                            <span class="model-badge" data-installed="true">
                              {t().models.installed}
                            </span>
                          </Show>
                        </div>
                        <p>{whyOf(model)}</p>
                        <p class="hint">
                          {modelSize(model.size_bytes)} · {t().models.ram(model.min_ram_gb)} · {model.license}
                        </p>
                        <Show when={busy(model)}>
                          <DownloadBar
                            percent={percent(model)}
                            label={t().models.progressOf(model.name)}
                            waiting={live()[model.id]?.state === "verifying"}
                          />
                          <p class="hint" role="status">
                            {status(model)}
                          </p>
                        </Show>
                        <Show when={model.load_failed}>
                          <p role="alert">{t().models.loadFailed}</p>
                        </Show>
                        <Show when={!busy(model) && !model.installed && model.downloaded_bytes > 0}>
                          <p class="hint">{t().models.kept(modelSize(model.downloaded_bytes))}</p>
                        </Show>
                        <Show when={failures()[model.id]}>
                          {(message) => <p role="alert">{t().models.failed(message())}</p>}
                        </Show>
                        <div class="model-actions">
                          <Show when={!busy(model) && !model.installed}>
                            <Button
                              type="button"
                              aria-label={`${model.downloaded_bytes > 0 ? t().models.resume : t().models.download} ${model.name}`}
                              disabled={anyBusy()}
                              onClick={() => void install(model)}
                            >
                              {model.downloaded_bytes > 0 ? t().models.resume : t().models.download}
                            </Button>
                          </Show>
                          <Show when={busy(model)}>
                            <Button
                              type="button"
                              aria-label={`${t().models.stop} ${model.name}`}
                              disabled={live()[model.id]?.state === "verifying"}
                              onClick={() => void act(() => cancelModel(model.id))}
                            >
                              {t().models.stop}
                            </Button>
                          </Show>
                          <Show when={model.installed}>
                            <Button
                              type="button"
                              aria-label={`${t().models.remove} ${model.name}`}
                              onClick={() => void remove(model)}
                            >
                              {t().models.remove}
                            </Button>
                          </Show>
                        </div>
                      </li>
                    )}
                  </For>
                </ul>
              </div>
            </Show>
          )}
        </For>
        <Show when={anyBusy()}>
          <p class="hint">{t().models.oneAtATime}</p>
        </Show>
        <Show when={error()}>
          {(message) => (
            <p role="alert">{message()}</p>
          )}
        </Show>
      </Show>
    </section>
  );
}
