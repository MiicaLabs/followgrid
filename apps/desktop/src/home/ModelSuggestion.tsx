import { createEffect, createSignal, For, Show } from "solid-js";
import type { ModelDto } from "@followgrid/protocol-ts";
import { Button } from "../components/Button";
import { CARD } from "../components/card";
import { Icon } from "../components/Icon";
import { useDaemonEvents } from "../events";
import { t } from "../i18n";
import { cancelModel, errorMessage, getAiSettings, installModel, listModels } from "../ipc";
import { store, stored } from "../storage";
import { minutesLeft, type DownloadStart } from "./downloadView";
import { Details } from "../components/Details";
import { DownloadBar } from "../components/DownloadBar";
import { modelSize } from "../rules/format";

const DISMISSED_KEY = "followgrid.models-suggestion-dismissed";

// A webview that cannot read its storage counts as dismissed, so the banner never blocks or nags.
const dismissed = () => stored(DISMISSED_KEY, "1") === "1";

/** The recommended transcription models that are not installed yet; search works without one. */
export const suggestedModels = (models: ModelDto[]): ModelDto[] =>
  models.filter((model) => model.recommended && !model.installed && model.family === "stt");

/**
 * Offers a transcription model while speech is set to this device and none is installed; downloads
 * start only when the user agrees. `shown` is whether the home screen is in view.
 */
export function ModelSuggestion(props: {
  shown: boolean;
  /** The screen already has its black button (record): the download is outlined. */
  secondary?: boolean;
}) {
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
  const [minutes, setMinutes] = createSignal<number | null>(null);
  let start: DownloadStart | null = null;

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
    setMinutes(null);
    start = null;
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
      if (event.id !== head) return;
      setReceived(event.done);
      start ??= { at_ms: Date.now(), bytes: event.done };
      setMinutes(minutesLeft(start, event.done, event.total, Date.now()));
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

  const totalBytes = () => rows().reduce((total, model) => total + model.size_bytes, 0);
  // What is here already: whole models, the one coming in, and what an earlier try left behind.
  const doneBytes = () =>
    rows().reduce(
      (total, model) =>
        total +
        (model.installed ? model.size_bytes : model.id === queue()[0] ? received() || model.downloaded_bytes : model.downloaded_bytes),
      0,
    );
  const percent = () => Math.min(100, Math.floor((doneBytes() / Math.max(1, totalBytes())) * 100));
  const progress = () => t().suggestion.progress(modelSize(doneBytes()), modelSize(totalBytes()));
  const kept = () => missing().reduce((total, model) => total + model.downloaded_bytes, 0);

  const view = () => {
    if (finished()) return "finished";
    if (running()) return verifying() ? "verifying" : "downloading";
    return error() === null ? "suggested" : "failed";
  };
  const title = () =>
    ({
      suggested: t().suggestion.title(modelSize(totalBytes())),
      downloading: t().suggestion.downloading,
      verifying: t().suggestion.verifying,
      finished: t().suggestion.doneTitle,
      failed: t().suggestion.failed,
    })[view()];

  const download = () => {
    setError(null);
    setOffered(missing().map((model) => model.id));
    void next(missing().map((model) => model.id));
  };

  const dismiss = () => {
    store(DISMISSED_KEY, "1");
    setHidden(true);
  };

  return (
    <Show when={!hidden() && (needed() || running() || finished())}>
      <aside class={`${CARD} model-banner`} data-failed={view() === "failed" ? "" : undefined} aria-labelledby="model-banner-title">
        <div role="status">
          <h2 id="model-banner-title" class="text-heading">
            <Show when={view() === "failed"}>
              <Icon name="circle-alert" size={14} />
            </Show>
            {title()}
          </h2>
        </div>
        <Show when={view() === "suggested"}>
          <p class="text-meta text-text-secondary">{t().suggestion.lead}</p>
          <Show when={kept() > 0}>
            <DownloadBar percent={percent()} label={t().suggestion.downloading} />
            <p class="text-meta text-text-secondary">{progress()}</p>
          </Show>
        </Show>
        <Show when={view() === "downloading" || view() === "verifying"}>
          <DownloadBar percent={percent()} label={t().suggestion.downloading} waiting={verifying()} />
          <p class="text-meta text-text-secondary">
            {verifying()
              ? t().suggestion.verifyingHelp
              : minutes() === null
                ? progress()
                : `${progress()}, ${t().suggestion.minutes(minutes()!)}`}
          </p>
        </Show>
        <Show when={view() === "finished"}>
          <p class="text-meta text-text-secondary">{t().suggestion.doneBody}</p>
        </Show>
        <Show when={view() === "failed"}>
          <p class="text-meta text-text-secondary">
            {t().suggestion.checkConnection}
            <Show when={kept() > 0}> {t().suggestion.kept(modelSize(kept()))}</Show>
          </p>
          <Details>
            <code>{error()}</code>
          </Details>
        </Show>
        <Show when={view() === "suggested"}>
          <Details>
            <For each={rows()}>{(model) => <p>{t().suggestion.facts(model.name, model.license, model.min_ram_gb)}</p>}</For>
          </Details>
        </Show>
        <Show when={view() !== "verifying"}>
          <div class="model-banner-actions">
            <Show when={view() === "suggested" || view() === "failed"}>
              <Button variant="ghost" onClick={dismiss}>
                {t().suggestion.notNow}
              </Button>
              <Button variant={props.secondary ? undefined : "solid"} onClick={download}>
                {view() === "failed" ? t().suggestion.retry : kept() > 0 ? t().models.resume : t().suggestion.download}
              </Button>
            </Show>
            <Show when={view() === "downloading"}>
              <Button onClick={() => void cancelModel(queue()[0]!).catch((failure) => setError(errorMessage(failure)))}>
                {t().models.cancel}
              </Button>
            </Show>
            <Show when={view() === "finished"}>
              <Button variant="solid" onClick={dismiss}>
                {t().suggestion.close}
              </Button>
            </Show>
          </div>
        </Show>
      </aside>
    </Show>
  );
}
