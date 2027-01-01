import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { Meter, MeterIndicator, MeterTrack } from "@ui-sdk/solid/meter";
import { sendNotification } from "@tauri-apps/plugin-notification";
import { createSignal, Match, onSettled, Show, Switch } from "solid-js";
import type { AudioSourceDto, PermissionDto, PermissionKindDto, PermissionStatusDto } from "@followgrid/protocol-ts";
import { Icon } from "../components/Icon";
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
import { FieldError, type Failure, SettingRow } from "./SettingRow";
import { acceleratorOf, callState, heardAlone, shortcutLabel, type CallState } from "./shortcutView";

const NOTIFICATIONS_ASKED_KEY = "followgrid.notifications-asked";

const toPercent = (peak: number) => Math.round(Math.min(1, Math.max(0, peak)) * 100);

const quiet = (): Record<AudioSourceDto, number> => ({ mic: 0, system: 0 });

type Tone = "status" | "danger";

/** A badge: ink when the state is good, red with a mark when something will not be recorded. */
function State(props: { tone?: Tone; children: string }) {
  return (
    <span class="badge" data-tone={props.tone}>
      <Show when={props.tone === "danger"}>
        <Icon name="circle-alert" size={12} />
      </Show>
      {props.children}
    </span>
  );
}

const micState = (status: PermissionStatusDto): { text: string; tone?: Tone } =>
  ({
    granted: { text: t().permissions.granted, tone: "status" as const },
    denied: { text: t().permissions.denied, tone: "danger" as const },
    unsupported: { text: t().permissions.unsupported },
    not_determined: { text: t().permissions.notAsked },
  })[status];

const systemState = (state: CallState): { text: string; tone?: Tone } =>
  ({
    verified: { text: t().permissions.verified, tone: "status" as const },
    silent: { text: t().permissions.noSound, tone: "danger" as const },
    denied: { text: t().permissions.denied, tone: "danger" as const },
    granted: { text: t().permissions.granted, tone: "status" as const },
    unchecked: { text: t().permissions.toVerify },
  })[state];

const notificationsAsked = () => {
  try {
    return localStorage.getItem(NOTIFICATIONS_ASKED_KEY) === "1";
  } catch {
    return false;
  }
};

/**
 * The two sources with their permission and level, then the test that moves the levels. Settings adds
 * notifications and the global shortcut; the first screen numbers the steps and leaves those out.
 */
export function PermissionOnboarding(props: {
  meetingLive: boolean;
  onboarding?: { onMicDenied: (denied: boolean) => void };
}) {
  const [permissions, setPermissions] = createSignal<PermissionDto[] | null>(null);
  const [shortcut, setShortcutInfo] = createSignal<ShortcutInfo | null>(null);
  const [recordingShortcut, setRecordingShortcut] = createSignal(false);
  const [asked, setAsked] = createSignal(notificationsAsked());
  const [running, setRunning] = createSignal(false);
  const [levels, setLevels] = createSignal(quiet());
  const [heard, setHeard] = createSignal<Record<AudioSourceDto, boolean>>({ mic: false, system: false });
  const [alone, setAlone] = createSignal<Record<AudioSourceDto, boolean>>({ mic: false, system: false });
  const [error, setError] = createSignal<Failure | null>(null);
  const [failure, setFailure] = createSignal<string | null>(null);
  let peaks = quiet();

  const mac = () => document.documentElement.dataset.os === "macos";

  const find = (kind: PermissionKindDto) => permissions()?.find((permission) => permission.kind === kind);
  const micDenied = () => find("microphone")?.status === "denied";
  const system = () => callState(find("system_audio")?.status, heard(), running());

  const refused = (failed: unknown) => setError({ message: t().failures.command, details: errorMessage(failed) });

  const refresh = () =>
    getPermissions()
      .then((list) => {
        setPermissions(list);
        props.onboarding?.onMicDenied(
          list.some((permission) => permission.kind === "microphone" && permission.status === "denied"),
        );
      })
      .catch(refused);

  const reset = () => {
    setHeard({ mic: false, system: false });
    setAlone({ mic: false, system: false });
    setFailure(null);
    peaks = quiet();
  };

  onSettled(() => {
    void refresh();
    if (!props.onboarding) {
      getShortcut()
        .then(setShortcutInfo)
        .catch(refused);
    }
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
      // A meeting takes over the audio input: a test cut short says nothing about the call's sound.
      if (running()) reset();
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
    const stopping = running();
    setError(null);
    try {
      if (stopping) {
        await stopAudioTest();
        setRunning(false);
        setLevels(quiet());
      } else {
        reset();
        await startAudioTest();
        setRunning(true);
      }
    } catch (failed) {
      if (stopping) refused(failed);
      else setFailure(errorMessage(failed));
    }
    void refresh();
  };

  const openSettings = async (kind: PermissionKindDto) => {
    try {
      await openPermissionSettings(kind);
    } catch (failed) {
      refused(failed);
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
    // Tab leaves the recording and moves on, so the keyboard is never trapped.
    if (event.key === "Tab") return stopRecording();
    event.preventDefault();
    event.stopPropagation();
    if (event.key === "Escape") return stopRecording();
    const accelerator = acceleratorOf(event);
    if (!accelerator) return;
    stopRecording();
    setShortcut(accelerator)
      .then(setShortcutInfo)
      .catch(() => setError({ message: t().permissions.shortcutRefused, details: null }));
  }

  const recordShortcut = () => {
    setError(null);
    setRecordingShortcut(true);
    window.addEventListener("keydown", recordKey, true);
  };

  // The first screen offers the system settings only where something is wrong; Settings, until it is allowed.
  const needsSettings = (kind: PermissionKindDto) => {
    const permission = find(kind);
    if (!permission || permission.settings_url === null) return false;
    if (kind === "system_audio" && system() === "silent") return true;
    if (permission.status === "granted") return false;
    // A test that fails with the microphone refused has its cause: the other source is not to blame.
    return !props.onboarding || permission.status === "denied" || (failure() !== null && !micDenied());
  };

  const settingsButton = (kind: PermissionKindDto, name: string) => (
    <Show when={needsSettings(kind)}>
      <Button aria-label={t().permissions.openSettingsFor(name)} onClick={() => void openSettings(kind)}>
        {t().permissions.openSettings}
      </Button>
    </Show>
  );

  const meter = (source: AudioSourceDto, name: string) => (
    <Meter data-source={source} value={levels()[source]} aria-label={name}>
      <MeterTrack>
        <MeterIndicator />
      </MeterTrack>
    </Meter>
  );

  const errorLine = () => <Show when={error()}>{(current) => <FieldError failure={current()} />}</Show>;
  const testFailure = () => ({
    message: `${t().permissions.testFailed} ${micDenied() ? t().permissions.allowMicRetry : t().failures.retry}`,
    details: failure(),
  });

  // One slot: what happened to the test takes the place of the instruction, so nothing is added under it.
  const testLine = () => (
    <span class="test-status" aria-live="polite">
      <Switch fallback={t().permissions.testText}>
        <Match when={props.meetingLive}>{t().permissions.busy}</Match>
        <Match when={alone().mic && alone().system}>
          <Icon name="check" size={14} />
          {t().permissions.separated}
        </Match>
        <Match when={running() && heard().mic && !heard().system}>{t().permissions.help}</Match>
      </Switch>
    </span>
  );

  return (
    <div class="set-page">
      <div class="surface set-list perm-steps" data-numbered={props.onboarding ? "" : undefined}>
        <SettingRow
          label={
            <>
              {t().permissions.mic}
              <Show when={find("microphone")}>
                {(permission) => (
                  <State tone={micState(permission().status).tone}>{micState(permission().status).text}</State>
                )}
              </Show>
            </>
          }
          help={micDenied() ? t().permissions.micLost : t().permissions.microphoneText}
          below={meter("mic", t().permissions.mic)}
        >
          {settingsButton("microphone", t().permissions.mic)}
        </SettingRow>
        <SettingRow
          label={
            <>
              {t().permissions.system}
              <Show when={permissions()}>
                <State tone={systemState(system()).tone}>{systemState(system()).text}</State>
              </Show>
            </>
          }
          help={
            system() === "denied"
              ? t().permissions.callLost
              : system() === "silent"
                ? t().permissions.silent
                : t().permissions.systemAudioText
          }
          below={meter("system", t().permissions.system)}
        >
          {settingsButton("system_audio", t().permissions.system)}
        </SettingRow>
        <SettingRow
          label={t().permissions.testTitle}
          help={failure() === null && !(props.onboarding && error()) ? testLine() : undefined}
          below={
            <>
              <Show when={failure() !== null}>
                <FieldError failure={testFailure()} />
              </Show>
              <Show when={props.onboarding}>{errorLine()}</Show>
            </>
          }
        >
          <Button disabled={permissions() === null || props.meetingLive} onClick={() => void toggle()}>
            {running()
              ? t().permissions.stopTest
              : heard().mic || heard().system
                ? t().permissions.restartTest
                : t().permissions.startTest}
          </Button>
        </SettingRow>
        <Show when={!props.onboarding}>
          <SettingRow
            label={
              <>
                {t().permissions.notifications}
                <State>{asked() ? t().permissions.asked : t().permissions.notAsked}</State>
              </>
            }
            help={asked() ? t().permissions.notificationsAsked : t().permissions.notificationsText}
          >
            <Show when={!asked()}>
              <Button onClick={askNotifications}>{t().permissions.allow}</Button>
            </Show>
          </SettingRow>
          <Show when={shortcut()}>
            {(current) => (
              <SettingRow
                label={
                  <>
                    {t().permissions.shortcut(shortcutLabel(current().accelerator, mac()))}
                    <State tone={current().active ? "status" : undefined}>
                      {current().active ? t().permissions.active : t().permissions.inactive}
                    </State>
                  </>
                }
                help={t().permissions.shortcutText}
              >
                <Button
                  data-variant="ghost"
                  aria-pressed={recordingShortcut() ? "true" : "false"}
                  onClick={() => (recordingShortcut() ? stopRecording() : recordShortcut())}
                >
                  {recordingShortcut() ? t().permissions.recording : t().permissions.edit}
                </Button>
              </SettingRow>
            )}
          </Show>
        </Show>
      </div>
      <Show when={!props.onboarding}>
        <div aria-live="polite">{errorLine()}</div>
      </Show>
    </div>
  );
}
