import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { Meter, MeterIndicator, MeterLabel, MeterTrack } from "@ui-sdk/solid/meter";
import { createSignal, onSettled, Show } from "solid-js";
import type { AudioSourceDto, PermissionDto, PermissionKindDto } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import {
  errorMessage,
  getPermissions,
  openPermissionSettings,
  startAudioTest,
  stopAudioTest,
} from "../ipc";

const label = (kind: PermissionKindDto) =>
  kind === "microphone" ? t().permissions.microphone : t().permissions.systemAudio;

/** Peak above which a stream counts as carrying sound. */
const SOUND_PEAK = 0.01;

const toPercent = (peak: number) => Math.round(Math.min(1, Math.max(0, peak)) * 100);

function statusText(permission: PermissionDto): string {
  switch (permission.status) {
    case "granted":
      return t().permissions.granted;
    case "denied":
      return t().permissions.denied;
    case "unsupported":
      return t().permissions.unsupported;
    case "not_determined":
      return permission.kind === "system_audio" ? t().permissions.confirmedByTest : t().permissions.notAsked;
  }
}

/** Permission status, a link to the system settings and a live test of both audio streams. */
export function PermissionOnboarding(props: { meetingLive: boolean }) {
  const [permissions, setPermissions] = createSignal<PermissionDto[] | null>(null);
  const [running, setRunning] = createSignal(false);
  const [levels, setLevels] = createSignal<Record<AudioSourceDto, number>>({ mic: 0, system: 0 });
  const [heard, setHeard] = createSignal<Record<AudioSourceDto, boolean>>({ mic: false, system: false });
  const [error, setError] = createSignal<string | null>(null);

  const refresh = () =>
    getPermissions()
      .then(setPermissions)
      .catch((failure) => setError(errorMessage(failure)));

  onSettled(() => {
    void refresh();
    // Back from the system settings: show the new state.
    window.addEventListener("focus", refresh);
    return () => {
      window.removeEventListener("focus", refresh);
      void stopAudioTest().catch(() => undefined);
    };
  });

  useDaemonEvents((event) => {
    if (event.type === "meeting_started") {
      // A meeting takes over the audio input.
      setRunning(false);
      setLevels({ mic: 0, system: 0 });
    }
    if (event.type === "audio_level" && running()) {
      setLevels((current) => ({ ...current, [event.source]: toPercent(event.peak) }));
      if (event.peak > SOUND_PEAK) setHeard((current) => ({ ...current, [event.source]: true }));
    }
  });

  const toggle = async () => {
    setError(null);
    try {
      if (running()) {
        await stopAudioTest();
        setRunning(false);
        setLevels({ mic: 0, system: 0 });
      } else {
        setHeard({ mic: false, system: false });
        await startAudioTest();
        setRunning(true);
      }
    } catch (failure) {
      setError(errorMessage(failure));
    }
    void refresh();
  };

  const openSettings = async (kind: PermissionKindDto) => {
    try {
      await openPermissionSettings(kind);
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const withSettings = () =>
    (permissions() ?? []).filter((permission) => permission.settings_url !== null);

  const row = (kind: PermissionKindDto) => {
    const permission = () => permissions()?.find((candidate) => candidate.kind === kind);
    return (
      <li class="permission">
        <Show when={permission()} fallback={<span>{label(kind)}</span>}>
          {(current) => (
            <>
              <span>{label(kind)}</span>
              <span class="permission-status">{statusText(current())}</span>
              <Show when={current().status !== "granted" && current().settings_url !== null}>
                <Button
                  data-variant="ghost"
                  aria-label={t().permissions.openSettingsFor(label(kind))}
                  onClick={() => void openSettings(kind)}
                >
                  {t().permissions.openSettings}
                </Button>
              </Show>
            </>
          )}
        </Show>
      </li>
    );
  };

  const meter = (source: AudioSourceDto, name: string) => (
    <Meter data-source={source} value={levels()[source]}>
      <MeterLabel>
        {name}
        <Show when={running() && heard()[source]}> · {t().permissions.working}</Show>
      </MeterLabel>
      <MeterTrack>
        <MeterIndicator />
      </MeterTrack>
    </Meter>
  );

  return (
    <section class="permissions" aria-labelledby="permissions-title">
      <h2 id="permissions-title">{t().permissions.title}</h2>
      <Show when={permissions()} fallback={<p role="status">{t().ai.loading}</p>}>
        <ul class="permission-list">
          {row("microphone")}
          {row("system_audio")}
        </ul>
      </Show>
      <div class="levels" role="group" aria-label={t().permissions.testLevels}>
        {meter("mic", t().permissions.mic)}
        {meter("system", t().permissions.system)}
      </div>
      <Button
        data-variant={running() ? undefined : "solid"}
        disabled={permissions() === null || props.meetingLive}
        onClick={() => void toggle()}
      >
        {running() ? t().permissions.stopTest : t().permissions.startTest}
      </Button>
      <p class="hint">{t().permissions.help}</p>
      <Show when={props.meetingLive}>
        <p role="status">{t().permissions.busy}</p>
      </Show>
      <div aria-live="polite">
        <Show when={error()}>
          {(message) => (
            <>
              <p role="alert">{message()}</p>
              <Show when={message().toLowerCase().includes("permission denied")}>
                {withSettings().map((permission) => (
                  <Button onClick={() => void openSettings(permission.kind)}>
                    {t().permissions.openWhatSettings(label(permission.kind))}
                  </Button>
                ))}
              </Show>
            </>
          )}
        </Show>
      </div>
    </section>
  );
}
