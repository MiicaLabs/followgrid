import { t } from "../i18n";
import { Icon } from "../components/Icon";
import { Notice } from "../components/Notice";
import { createMemo, createSignal, onSettled, Show } from "solid-js";
import type { AudioAppsDto } from "@followgrid/protocol-ts";
import { errorMessage, getAudioApps, setAudioApp } from "../ipc";
import { Select } from "../components/Select";
import { HELP, Rows, RowWarning, Section, SettingRow } from "./SettingRow";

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
    // The id is only shown to tell two apps of the same name apart.
    const listed = current.apps.map((app) => ({
      value: app.id,
      label: current.apps.some((other) => other.id !== app.id && other.name === app.name)
        ? `${app.name} (${app.id})`
        : app.name,
    }));
    if (current.selected !== null && !listed.some((item) => item.value === current.selected)) {
      listed.push({ value: current.selected, label: t().captureApp.notRunning(current.selected) });
    }
    return [{ value: WHOLE_SYSTEM, label: t().captureApp.wholeSystem }, ...listed];
  });

  const choose = async (value: string) => {
    try {
      await setAudioApp(value === WHOLE_SYSTEM ? null : value);
      await refresh();
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const waits = () => {
    const current = apps();
    return current !== null && current.selected !== null && !current.apps.some((app) => app.id === current.selected);
  };

  return (
    <Section id="capture-app" title={t().captureApp.section}>
      <Rows>
        <SettingRow
          id="capture-app-title"
          label={t().captureApp.title}
          help={t().captureApp.help}
          below={
            <>
              <Show when={waits()}>
                <RowWarning role="status">{t().captureApp.waits}</RowWarning>
              </Show>
              <Show when={error()}>
                {(message) => (
                  <Notice role="alert" details={message()} onRetry={() => void refresh()}>
                    {t().failures.captureApp}
                  </Notice>
                )}
              </Show>
            </>
          }
        >
          <Show when={apps()} fallback={<p role="status">{error() ? "" : t().ai.loading}</p>}>
            {(current) => (
              <Select
                value={current().selected ?? WHOLE_SYSTEM}
                items={items()}
                labelledBy="capture-app-title"
                describedBy="capture-app-title-help"
                // The apps playing sound change all the time.
                onOpen={() => void refresh()}
                footer={t().captureApp.missing}
                onChange={(value) => void choose(value)}
              />
            )}
          </Show>
        </SettingRow>
      </Rows>
      <p class={`flex items-start gap-2 [&>.icon]:mt-0.5 ${HELP}`}>
        <Icon name="headphones" />
        {t().captureApp.phones}
      </p>
    </Section>
  );
}
