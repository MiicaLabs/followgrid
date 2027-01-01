import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { Meter, MeterIndicator, MeterLabel, MeterTrack } from "@ui-sdk/solid/meter";
import { sendNotification } from "@tauri-apps/plugin-notification";
import { createSignal, onSettled, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import type { AudioSourceDto, PermissionDto, PermissionKindDto } from "@followgrid/protocol-ts";
import { Icon, type IconName } from "../components/Icon";
import { useDaemonEvents } from "../events";
import {
  errorMessage,
  getPermissions,
  getShortcut,
  openPermissionSettings,
  setShortcut,
  startAudioTest,
  stopAudioTest,
  type ShortcutInfo,
} from "../ipc";
import { acceleratorOf, heardAlone, shortcutLabel } from "./shortcutView";

const NOTIFICATIONS_ASKED_KEY = "followgrid.notifications-asked";

const label = (kind: PermissionKindDto) =>
  kind === "microphone" ? t().permissions.microphone : t().permissions.systemAudio;

const toPercent = (peak: number) => Math.round(Math.min(1, Math.max(0, peak)) * 100);

const quiet = (): Record<AudioSourceDto, number> => ({ mic: 0, system: 0 });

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

/** A badge, with a check when the state is good. */
function State(props: { ok: boolean; children: string }) {
  return (
    <span class="badge" data-tone={props.ok ? "status" : undefined}>
      <Show when={props.ok}>
        <Icon name="check" size={12} />
      </Show>
      {props.children}
    </span>
  );
}

function Row(props: { icon: IconName; title: string; text: string; children: JSX.Element }) {
  return (
    <li class="permission">
      <span class="permission-plate">
        <Icon name={props.icon} size={18} />
      </span>
      <span class="permission-text">
        <strong>{props.title}</strong>
        <span>{props.text}</span>
      </span>
      {props.children}
    </li>
  );
}

const notificationsAsked = () => {
  try {
    return localStorage.getItem(NOTIFICATIONS_ASKED_KEY) === "1";
  } catch {
    return false;
  }
};

/** Permissions, notifications and the global shortcut as one list, then a live test of both audio streams. */
export function PermissionOnboarding(props: { meetingLive: boolean }) {
  const [permissions, setPermissions] = createSignal<PermissionDto[] | null>(null);
  const [shortcut, setShortcutInfo] = createSignal<ShortcutInfo | null>(null);
  const [recordingShortcut, setRecordingShortcut] = createSignal(false);
  const [asked, setAsked] = createSignal(notificationsAsked());
  const [running, setRunning] = createSignal(false);
  const [levels, setLevels] = createSignal(quiet());
  const [heard, setHeard] = createSignal<Record<AudioSourceDto, boolean>>({ mic: false, system: false });
  const [alone, setAlone] = createSignal<Record<AudioSourceDto, boolean>>({ mic: false, system: false });
  const [error, setError] = createSignal<string | null>(null);
  let peaks = quiet();

  const mac = () => document.documentElement.dataset.os === "macos";

  const refresh = () =>
    getPermissions()
      .then(setPermissions)
      .catch((failure) => setError(errorMessage(failure)));

  onSettled(() => {
    void refresh();
    getShortcut()
      .then(setShortcutInfo)
      .catch((failure) => setError(errorMessage(failure)));
    // Back from the system settings: show the new state.
    window.addEventListener("focus", refresh);
    return () => {
      window.removeEventListener("focus", refresh);
      window.removeEventListener("keydown", recordKey, true);
      void stopAudioTest().catch(() => undefined);
    };
  });

  useDaemonEvents((event) => {
    if (event.type === "meeting_started") {
      // A meeting takes over the audio input.
      setRunning(false);
      setLevels(quiet());
    }
    if (event.type === "audio_level" && running()) {
      peaks = { ...peaks, [event.source]: event.peak };
      setLevels((current) => ({ ...current, [event.source]: toPercent(event.peak) }));
      if (event.peak > 0.01) setHeard((current) => ({ ...current, [event.source]: true }));
      if (heardAlone(peaks, event.source)) setAlone((current) => ({ ...current, [event.source]: true }));
    }
  });

  const toggle = async () => {
    setError(null);
    try {
      if (running()) {
        await stopAudioTest();
        setRunning(false);
        setLevels(quiet());
      } else {
        setHeard({ mic: false, system: false });
        setAlone({ mic: false, system: false });
        peaks = quiet();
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

  // On desktop the system's answer cannot be read back: the first notification is what makes it ask.
  const askNotifications = () => {
    sendNotification({ title: "Followgrid", body: t().permissions.notificationTest });
    try {
      localStorage.setItem(NOTIFICATIONS_ASKED_KEY, "1");
    } catch {
      // Asked again on the next visit.
    }
    setAsked(true);
  };

  function stopRecording() {
    window.removeEventListener("keydown", recordKey, true);
    setRecordingShortcut(false);
  }

  function recordKey(event: KeyboardEvent) {
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") return stopRecording();
    const accelerator = acceleratorOf(event);
    if (!accelerator) return;
    stopRecording();
    setShortcut(accelerator)
      .then(setShortcutInfo)
      .catch(() => setError(t().permissions.shortcutRefused));
  }

  const recordShortcut = () => {
    setError(null);
    setRecordingShortcut(true);
    window.addEventListener("keydown", recordKey, true);
  };

  const withSettings = () =>
    (permissions() ?? []).filter((permission) => permission.settings_url !== null);

  const permissionState = (kind: PermissionKindDto) => {
    const permission = () => permissions()?.find((candidate) => candidate.kind === kind);
    return (
      <Show when={permission()}>
        {(current) => (
          <>
            <State ok={current().status === "granted"}>{statusText(current())}</State>
            <Show when={current().status !== "granted" && current().settings_url !== null}>
              <Button
                aria-label={t().permissions.openSettingsFor(label(kind))}
                onClick={() => void openSettings(kind)}
              >
                {t().permissions.openSettings}
              </Button>
            </Show>
          </>
        )}
      </Show>
    );
  };

  const meter = (source: AudioSourceDto, icon: IconName, name: string) => (
    <Meter data-source={source} value={levels()[source]}>
      <MeterLabel>
        <Icon name={icon} size={14} />
        {name}
      </MeterLabel>
      <MeterTrack>
        <MeterIndicator />
      </MeterTrack>
    </Meter>
  );

  return (
    <div class="permissions">
      <section class="settings-step" aria-labelledby="permissions-title">
        <h2 id="permissions-title">{t().permissions.title}</h2>
        <p class="hint">{t().permissions.intro}</p>
        <ul class="permission-list">
          <Row icon="mic" title={t().permissions.microphone} text={t().permissions.microphoneText}>
            {permissionState("microphone")}
          </Row>
          <Row icon="volume-2" title={t().permissions.systemAudio} text={t().permissions.systemAudioText}>
            {permissionState("system_audio")}
          </Row>
          <Row
            icon="info"
            title={t().permissions.notifications}
            text={asked() ? t().permissions.notificationsAsked : t().permissions.notificationsText}
          >
            <State ok={false}>{asked() ? t().permissions.asked : t().permissions.notAsked}</State>
            <Show when={!asked()}>
              <Button onClick={askNotifications}>
                <Icon name="plus" />
                {t().permissions.allow}
              </Button>
            </Show>
          </Row>
          <Show when={shortcut()}>
            {(current) => (
              <Row
                icon="sliders-horizontal"
                title={t().permissions.shortcut(shortcutLabel(current().accelerator, mac()))}
                text={t().permissions.shortcutText}
              >
                <State ok={current().active}>
                  {current().active ? t().permissions.active : t().permissions.inactive}
                </State>
                <Button
                  data-variant="ghost"
                  aria-pressed={recordingShortcut() ? "true" : "false"}
                  onClick={() => (recordingShortcut() ? stopRecording() : recordShortcut())}
                >
                  <Icon name="pencil" />
                  {recordingShortcut() ? t().permissions.recording : t().permissions.edit}
                </Button>
              </Row>
            )}
          </Show>
        </ul>
      </section>
      <div class="ai-columns">
        <section class="settings-step" aria-labelledby="levels-title">
          <h2 id="levels-title">{t().permissions.levelsTitle}</h2>
          <p class="hint">{t().permissions.levelsText}</p>
          <div class="levels" role="group" aria-label={t().permissions.testLevels}>
            {meter("mic", "mic", t().permissions.mic)}
            {meter("system", "volume-2", t().permissions.system)}
            <div class="levels-foot">
              <p role="status">
                <Show when={alone().mic && alone().system}>
                  <Icon name="check" size={14} />
                  {t().permissions.separated}
                </Show>
              </p>
              <Button
                data-variant={running() ? undefined : "solid"}
                disabled={permissions() === null || props.meetingLive}
                onClick={() => void toggle()}
              >
                {running() ? t().permissions.stopTest : t().permissions.startTest}
              </Button>
            </div>
          </div>
          <Show when={running() && heard().mic && !heard().system}>
            <p class="hint">{t().permissions.help}</p>
          </Show>
          <Show when={props.meetingLive}>
            <p role="status">{t().permissions.busy}</p>
          </Show>
        </section>
      </div>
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
    </div>
  );
}
