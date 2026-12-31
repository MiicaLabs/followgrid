import { Button } from "../components/Button";
import { t } from "../i18n";
import { ConfirmDialog } from "../components/ConfirmDialog";
import { Icon } from "../components/Icon";
import { DownloadBar } from "../components/DownloadBar";
import { Notice } from "../components/Notice";
import { createSignal, For, onSettled, Show } from "solid-js";
import type { ModelDto, ModelStateDto } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { cancelModel, deleteModel, errorMessage, installModel, listModels } from "../ipc";
import { modelSize } from "../rules/format";
import { HELP, RowWarning, SettingRow, STATUS } from "./SettingRow";

/** Where a running download stands, from the last `model_progress` event. */
interface Live {
  done: number;
  total: number;
  state: ModelStateDto;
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

  const remove = (model: ModelDto) => act(() => deleteModel(model.id));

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
  help?: string;
}) {
  const { store } = props;
  // The model stays named while the question fades out.
  const [removing, setRemoving] = createSignal<ModelDto | null>(null);
  const [asking, setAsking] = createSignal(false);
  const models = () => store.models().filter((model) => model.family === props.family);
  const verifying = (model: ModelDto) => store.live()[model.id]?.state === "verifying";
  const paused = (model: ModelDto) => !store.busy(model) && !model.installed && model.downloaded_bytes > 0;
  return (
    <Show when={store.loaded()} fallback={<SettingRow help={<span role="status">{t().models.loading}</span>} />}>
      <For each={models()}>
        {(model) => (
          <SettingRow
            label={model.name}
            help={
              <>
                <Show when={props.help}>
                  {props.help}
                  <br />
                </Show>
                {modelSize(model.size_bytes)} · {model.license} · {t().models.ram(model.min_ram_gb)}
              </>
            }
            below={
              <>
                <Show when={store.busy(model) || paused(model)}>
                  <DownloadBar percent={store.percent(model)} label={t().models.progressOf(model.name)} waiting={verifying(model)} />
                  <p class={HELP} role="status">
                    {verifying(model)
                      ? t().models.verifying
                      : t().models.progress(modelSize(store.received(model)), modelSize(model.size_bytes))}
                  </p>
                </Show>
                <Show when={model.load_failed}>
                  <RowWarning role="alert">{t().models.loadFailed}</RowWarning>
                </Show>
                <Show when={store.failures()[model.id]}>
                  {(message) => (
                    <Notice role="alert" details={message()}>
                      {t().failures.download}
                    </Notice>
                  )}
                </Show>
              </>
            }
          >
            <Show when={model.installed}>
              <span class={STATUS}>
                <Icon name="check" size={14} />
                {t().models.installed}
              </span>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                aria-label={`${t().models.remove} ${model.name}`}
                onClick={() => {
                  setRemoving(model);
                  setAsking(true);
                }}
              >
                {t().models.deleteConfirm}
              </Button>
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
      <ConfirmDialog
        open={asking()}
        title={t().models.deleteTitle(removing()?.name ?? "")}
        description={t().models.deleteDescription}
        confirmLabel={t().models.deleteConfirm}
        onClose={() => setAsking(false)}
        onConfirm={() => void store.remove(removing()!)}
      />
      <Show when={store.error()}>
        {(message) => (
          <SettingRow
            below={
              <Notice role="alert" details={message()} onRetry={() => void store.refresh()}>
                {t().failures.models}
              </Notice>
            }
          />
        )}
      </Show>
    </Show>
  );
}
