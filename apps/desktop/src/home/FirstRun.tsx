import { Button } from "@ui-sdk/solid/button";
import { createSignal, onSettled, Show } from "solid-js";
import { EmptyArt } from "../components/EmptyPage";
import { t } from "../i18n";
import { getShortcut } from "../ipc";
import { shortcutLabel } from "../rules/shortcut";
import { onMac } from "../rules/system";

/** No meeting yet: the one thing to do. */
export function FirstRun(props: { onRecord: (event: MouseEvent) => void }) {
  const [keys, setKeys] = createSignal<string | null>(null);
  // Only a shortcut the system accepted is worth naming.
  onSettled(() => {
    void getShortcut().then(
      ({ accelerator, active }) =>
        setKeys(active ? shortcutLabel(accelerator, onMac()) : null),
      () => undefined,
    );
  });
  return (
    <div class="empty-page first-run">
      <EmptyArt name="first" />
      <h1>{t().firstRun.title}</h1>
      <p>{t().firstRun.text}</p>
      <Button data-variant="solid" data-size="lg" onClick={props.onRecord}>
        <span class="rec-dot" aria-hidden="true" />
        {t().sidebar.newRecording}
      </Button>
      <p class="hint">
        {t().popover.noBot}
        <Show when={keys()}>{(shortcut) => <> {t().firstRun.shortcut(shortcut())}</>}</Show>
      </p>
    </div>
  );
}
