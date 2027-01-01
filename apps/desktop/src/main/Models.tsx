import { t, language } from "../i18n";
import { Notice } from "../components/Notice";
import { confirm } from "@ui-sdk/solid/alert-dialog";
import { Button } from "@ui-sdk/solid/button";
import { createSignal, For, onSettled, Show } from "solid-js";
import type { ModelDto, ModelStateDto } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { cancelModel, deleteModel, errorMessage, installModel, listModels } from "../ipc";
import { Details, SettingRow } from "./SettingRow";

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
    let refused: string | null = null;
    try {
      await action();
    } catch (failure) {
      refused = errorMessage(failure);
    }
    // Read again first: a successful read clears the error.
    await refresh();
    if (refused !== null) setError(refused);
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
    received,
    install,
    refresh,
    remove,
    stop: (model: ModelDto) => act(() => cancelModel(model.id)),
  };
}

export type ModelsStore = ReturnType<typeof createModels>;

/** The models of one family as Settings rows: what can be done with each, its download, then its technical facts. */
export function ModelRows(props: {
  store: ModelsStore;
  family: ModelDto["family"];
  help: string;
  /** Names the row where no section title or radio does. */
  label?: string;
  installedBadge?: boolean;
}) {
  const { store } = props;
  const models = () => store.models().filter((model) => model.family === props.family);
  const verifying = (model: ModelDto) => store.live()[model.id]?.state === "verifying";
  const paused = (model: ModelDto) => !store.busy(model) && !model.installed && model.downloaded_bytes > 0;
  return (
    <Show when={store.loaded()} fallback={<SettingRow help={<span role="status">{t().models.loading}</span>} />}>
      <For each={models()}>
        {(model) => (
          <SettingRow
            label={props.label ?? (models().length > 1 ? model.name : undefined)}
            help={props.help}
            below={
              <>
                <Show when={store.busy(model) || paused(model)}>
                  <DownloadBar percent={store.percent(model)} label={t().models.progressOf(model.name)} waiting={verifying(model)} />
                </Show>
                <Show when={model.load_failed}>
                  <p class="field-error" role="alert">
                    {t().models.loadFailed}
                  </p>
                </Show>
                <Show when={store.failures()[model.id]}>
                  {(message) => (
                    <Notice role="alert" details={message()}>
                      {t().failures.download}
                    </Notice>
                  )}
                </Show>
                <Details>
                  <p>
                    {model.name} · {modelSize(model.size_bytes)} · {model.license} · {t().models.ram(model.min_ram_gb)}
                  </p>
                  <Show when={model.installed}>
                    <Button type="button" data-size="sm" aria-label={`${t().models.remove} ${model.name}`} onClick={() => void store.remove(model)}>
                      {t().models.remove}
                    </Button>
                  </Show>
                </Details>
              </>
            }
          >
            <Show when={props.installedBadge && model.installed}>
              <span class="badge" data-tone="status">
                {t().models.installed}
              </span>
            </Show>
            {/* The size before a download, how far it got after. */}
            <Show when={!model.installed}>
              <span class="set-saved" role="status">
                {verifying(model)
                  ? t().models.verifying
                  : store.busy(model) || paused(model)
                    ? t().models.progress(modelSize(store.received(model)), modelSize(model.size_bytes))
                    : modelSize(model.size_bytes)}
              </span>
            </Show>
            <Show when={!store.busy(model) && !model.installed}>
              <Button
                type="button"
                aria-label={`${paused(model) ? t().models.resume : t().models.download} ${model.name}`}
                disabled={store.anyBusy()}
                onClick={() => void store.install(model)}
              >
                {paused(model) ? t().models.resume : t().models.download}
              </Button>
            </Show>
            <Show when={store.busy(model)}>
              <Button
                type="button"
                aria-label={`${t().models.cancel} ${model.name}`}
                disabled={verifying(model)}
                onClick={() => void store.stop(model)}
              >
                {t().models.cancel}
              </Button>
            </Show>
          </SettingRow>
        )}
      </For>
      <Show when={store.error()}>
        {(message) => (
          <Notice role="alert" details={message()} onRetry={() => void store.refresh()}>
            {t().failures.models}
          </Notice>
        )}
      </Show>
    </Show>
  );
}
