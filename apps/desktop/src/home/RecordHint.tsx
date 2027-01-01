import { createSignal, onSettled, Show } from "solid-js";
import { t } from "../i18n";
import { getShortcut } from "../ipc";
import { shortcutLabel } from "../rules/shortcut";
import { onMac } from "../rules/system";

/** Under the button that starts a recording: nobody joins the call, and the keys that do the same. */
export function RecordHint() {
  const [keys, setKeys] = createSignal<string | null>(null);
  // Only a shortcut the system accepted is worth naming.
  onSettled(() => {
    void getShortcut().then(
      ({ accelerator, active }) => setKeys(active ? shortcutLabel(accelerator, onMac()) : null),
      () => undefined,
    );
  });
  return (
    <p class="text-meta text-text-muted">
      {t().popover.noBot}
      <Show when={keys()}>{(shortcut) => <> {t().firstRun.shortcut(shortcut())}</>}</Show>
    </p>
  );
}
