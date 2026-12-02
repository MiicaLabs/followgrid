import { Button } from "@ui-sdk/solid/button";
import { Field, FieldLabel } from "@ui-sdk/solid/field";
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
      listed.push({ value: current.selected, label: `${current.selected} (not running)` });
    }
    return [{ value: WHOLE_SYSTEM, label: "Whole system" }, ...listed];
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
    <section class="capture-app" aria-labelledby="capture-app-title">
      <h2 id="capture-app-title">Sound to record</h2>
      <Show when={apps()} fallback={<p role="status">Loading…</p>}>
        {(current) => (
          <>
            <Field>
              <FieldLabel>Record</FieldLabel>
              <Select
                value={current().selected ?? WHOLE_SYSTEM}
                items={items()}
                aria-describedby="capture-app-help"
                onValueChange={(value) => void choose(value as string | null)}
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <For each={items()}>{(item) => <SelectItem value={item.value}>{item.label}</SelectItem>}</For>
                </SelectContent>
              </Select>
            </Field>
            <Button onClick={() => void refresh()}>Refresh the list</Button>
            <p id="capture-app-help" class="hint">
              Only apps playing sound now are listed. The choice applies from the next recording, and
              a recording does not start if the chosen app is not running. Your microphone is not
              filtered: wear headphones so it does not pick up the other side of the call.
            </p>
          </>
        )}
      </Show>
      <Show when={error()}>
        {(message) => <p role="alert">{message()}</p>}
      </Show>
    </section>
  );
}
