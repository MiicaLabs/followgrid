import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { createMemo, createSignal, For, onSettled, Show } from "solid-js";
import type { AudioAppsDto } from "@followgrid/protocol-ts";
import { errorMessage, getAudioApps, setAudioApp } from "../ipc";

/** Stands for "no app chosen" in the list; never a real bundle id or executable name. */
const WHOLE_SYSTEM = "__whole_system__";

/** Which sound is recorded: the whole system, or one app that is playing sound now. */
export function CaptureApp() {
  const [apps, setApps] = createSignal<AudioAppsDto | null>(null);
  const [error, setError] = createSignal<string | null>(null);

  const refresh = async () => {
    try {
      setApps(await getAudioApps());
      setError(null);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  onSettled(() => {
    void refresh();
  });

  // The stored app stays listed when it is not playing, so the choice is never hidden.
  const items = createMemo(() => {
    const current = apps();
    if (current === null) return [];
    const listed = current.apps.map((app) => ({ value: app.id, label: `${app.name} (${app.id})` }));
    if (current.selected !== null && !listed.some((item) => item.value === current.selected)) {
      listed.push({ value: current.selected, label: t().captureApp.notRunning(current.selected) });
    }
    return [{ value: WHOLE_SYSTEM, label: t().captureApp.wholeSystem }, ...listed];
  });

  const choose = async (value: string | null) => {
    if (value === null) return;
    try {
      await setAudioApp(value === WHOLE_SYSTEM ? null : value);
      await refresh();
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  return (
    <section class="settings-step" aria-labelledby="capture-app-title">
      <h2 id="capture-app-title">{t().captureApp.title}</h2>
      <p id="capture-app-help" class="hint">
        {t().captureApp.help}
      </p>
      <Show when={apps()} fallback={<p role="status">{t().ai.loading}</p>}>
        {(current) => (
          <div class="settings-row">
            <Select
              value={current().selected ?? WHOLE_SYSTEM}
              items={items()}
              onValueChange={(value) => void choose(value as string | null)}
            >
              <SelectTrigger aria-labelledby="capture-app-title" aria-describedby="capture-app-help">
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <For each={items()}>{(item) => <SelectItem value={item.value}>{item.label}</SelectItem>}</For>
              </SelectContent>
            </Select>
            <Button onClick={() => void refresh()}>{t().captureApp.refresh}</Button>
          </div>
        )}
      </Show>
      <Show when={error()}>
        {(message) => <p role="alert">{message()}</p>}
      </Show>
    </section>
  );
}
