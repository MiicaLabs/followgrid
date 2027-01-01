import { Button } from "../components/Button";
import { t } from "../i18n";
import { createSignal, Match, onSettled, Show, Switch } from "solid-js";
import type { AudioSourceDto, PermissionDto, PermissionKindDto, PermissionStatusDto } from "@followgrid/protocol-ts";
import { Badge } from "../components/Badge";
import { CARD } from "../components/card";
import { LevelBars } from "../components/LevelBars";
import { Icon } from "../components/Icon";
import { useDaemonEvents } from "../events";
import {
  errorMessage,
  getPermissions,
  openPermissionSettings,
  startAudioTest,
  stopAudioTest,
} from "../ipc";
import { FieldError, type Failure, HELP, Rows, RowWarning, SettingRow } from "./SettingRow";
import { carriesSound, toPercent } from "../rules/soundLevel";
import { callState, heardAlone, type CallState } from "./audioTest";


const quiet = (): Record<AudioSourceDto, number> => ({ mic: 0, system: 0 });

const micState = (status: PermissionStatusDto): string =>
  ({
    granted: t().permissions.granted,
    denied: t().permissions.denied,
    unsupported: t().permissions.unsupported,
    not_determined: t().permissions.notAsked,
  })[status];

const systemState = (state: CallState): string =>
  ({
    verified: t().permissions.verified,
    silent: t().permissions.noSound,
    denied: t().permissions.denied,
    granted: t().permissions.granted,
    unchecked: t().permissions.toVerify,
  })[state];

/** One source: whether it is allowed, its level during the test, and what to do when it will not be recorded. */
function SourceCard(props: {
  source: AudioSourceDto;
  text: string;
  state?: string;
  level: number;
  warning?: string;
  /** Set when the system settings can help. */
  onSettings?: () => void;
}) {
  const name = () => t().permissions[props.source];
  return (
    <section class={`${CARD} row-span-2 grid min-w-0 grid-rows-subgrid gap-y-4 p-5.5!`} aria-label={name()}>
      <div class="flex items-start justify-between gap-2">
        <div class="min-w-0">
          <strong class="block text-label">{name()}</strong>
          <p class={HELP}>{props.text}</p>
        </div>
        <Show when={props.state}>{(state) => <Badge>{state()}</Badge>}</Show>
      </div>
      {/* The two cards share their rows, so both drawings stand on one line whatever the texts take. */}
      <div class="flex flex-col gap-4">
        <LevelBars source={props.source} level={props.level} label={name()} />
        <Show when={props.warning}>
          <RowWarning>{props.warning}</RowWarning>
        </Show>
        <Show when={props.onSettings}>
          {(open) => (
            <Button class="self-start" size="sm" aria-label={t().permissions.openSettingsFor(name())} onClick={() => open()()}>
              {t().permissions.openSettings}
            </Button>
          )}
        </Show>
      </div>
    </section>
  );
}

/**
 * The two sources with their permission and level, then the test that moves the levels.
 */
export function AudioPermissions(props: {
  meetingLive: boolean;
  onboarding?: { onMicDenied: (denied: boolean) => void };
}) {
  const [permissions, setPermissions] = createSignal<PermissionDto[] | null>(null);
  const [running, setRunning] = createSignal(false);
  const [levels, setLevels] = createSignal(quiet());
  const [heard, setHeard] = createSignal<Record<AudioSourceDto, boolean>>({ mic: false, system: false });
  const [alone, setAlone] = createSignal<Record<AudioSourceDto, boolean>>({ mic: false, system: false });
  const [error, setError] = createSignal<Failure | null>(null);
  const [failure, setFailure] = createSignal<string | null>(null);
  let peaks = quiet();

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
    // Back from the system settings: show the new state.
    window.addEventListener("focus", refresh);
    return () => {
      window.removeEventListener("focus", refresh);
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
      if (carriesSound(event.peak)) setHeard((current) => ({ ...current, [event.source]: true }));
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

  // The first screen offers the system settings only where something is wrong; Settings, until it is allowed.
  const needsSettings = (kind: PermissionKindDto) => {
    const permission = find(kind);
    if (!permission || permission.settings_url === null) return false;
    if (kind === "system_audio" && system() === "silent") return true;
    if (permission.status === "granted") return false;
    // A test that fails with the microphone refused has its cause: the other source is not to blame.
    return !props.onboarding || permission.status === "denied" || (failure() !== null && !micDenied());
  };

  const errorLine = () => <Show when={error()}>{(current) => <FieldError failure={current()} />}</Show>;
  const testFailure = () => ({
    message: `${t().permissions.testFailed} ${micDenied() ? t().permissions.allowMicRetry : t().failures.retry}`,
    details: failure(),
  });

  const separated = () => alone().mic && alone().system;

  return (
    <div class="flex flex-col gap-3.5">
      <div class="grid grid-cols-2 gap-3.5">
        <SourceCard
          source="mic"
          text={t().permissions.microphoneText}
          state={find("microphone") && micState(find("microphone")!.status)}
          level={levels().mic}
          warning={micDenied() ? t().permissions.micLost : undefined}
          onSettings={needsSettings("microphone") ? () => void openSettings("microphone") : undefined}
        />
        <SourceCard
          source="system"
          text={t().permissions.systemAudioText}
          state={permissions() ? systemState(system()) : undefined}
          level={levels().system}
          warning={
            system() === "denied" ? t().permissions.callLost : system() === "silent" ? t().permissions.silent : undefined
          }
          onSettings={needsSettings("system_audio") ? () => void openSettings("system_audio") : undefined}
        />
      </div>
      <Rows>
        <SettingRow
          label={t().permissions.testTitle}
          help={
            <span aria-live="polite">
              <Switch fallback={t().permissions.testText}>
                <Match when={props.meetingLive}>{t().permissions.busy}</Match>
                <Match when={running() && heard().mic && !heard().system}>{t().permissions.help}</Match>
              </Switch>
            </span>
          }
          below={
            <>
              <Show when={failure() !== null}>
                <FieldError failure={testFailure()} />
              </Show>
              {errorLine()}
            </>
          }
        >
          <Button
            // The first screen keeps its one black button for the way on.
            variant={!props.onboarding && !running() && !heard().mic && !heard().system ? "solid" : "outline"}
            disabled={permissions() === null || props.meetingLive}
            onClick={() => void toggle()}
          >
            {running()
              ? t().permissions.stopTest
              : heard().mic || heard().system
                ? t().permissions.restartTest
                : t().permissions.startTest}
          </Button>
        </SettingRow>
      </Rows>
      <p class="flex items-center gap-2.5 px-1 empty:absolute" role="status">
        <Show when={separated()}>
          <Icon name="check" />
          {t().permissions.separated}
        </Show>
      </p>
    </div>
  );
}
