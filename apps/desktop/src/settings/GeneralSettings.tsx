import { sendNotification } from "@tauri-apps/plugin-notification";
import { createSignal, For, onSettled, Show } from "solid-js";
import { KeyCap } from "../components/Badge";
import { Button } from "../components/Button";
import { Switch } from "../components/Switch";
import { languageChoice, setLanguageChoice, t, type LanguageChoice } from "../i18n";
import {
  errorMessage,
  type General,
  getGeneral,
  getShortcut,
  setLogin,
  setNotifyReady,
  setShortcut,
  type ShortcutInfo,
} from "../ipc";
import { Select } from "../components/Select";
import { type Failure, FieldError, PAGE, Rows, Section, SettingRow } from "./SettingRow";
import { acceleratorOf, shortcutKeys } from "../rules/shortcut";
import { onMac } from "../rules/system";

/** Which row a failure belongs to; `load` when the settings could not be read. */
type Target = "load" | "login" | "shortcut" | "notify";

/** Language, opening at login, the global shortcut and the notification that a meeting is ready. */
export function GeneralSettings() {
  const [general, setGeneral] = createSignal<General | null>(null);
  const [shortcut, setShortcutInfo] = createSignal<ShortcutInfo | null>(null);
  const [recording, setRecording] = createSignal(false);
  const [busy, setBusy] = createSignal(false);
  const [error, setError] = createSignal<({ target: Target } & Failure) | null>(null);

  // Language names are written in their own language so each is found whatever the UI shows.
  const languages = () => [
    { value: "system", label: t().language.system },
    { value: "en", label: "English" },
    { value: "fr", label: "Français" },
  ];

  const load = async () => {
    try {
      const [nextGeneral, nextShortcut] = await Promise.all([getGeneral(), getShortcut()]);
      setGeneral(nextGeneral);
      setShortcutInfo(nextShortcut);
      setError((current) => (current?.target === "load" ? null : current));
    } catch (failure) {
      // A value that may be out of date is not shown as the current one.
      setGeneral(null);
      setShortcutInfo(null);
      setError({ target: "load", message: t().failures.general, details: errorMessage(failure) });
    }
  };

  const change = async (target: Target, action: () => Promise<General>) => {
    setBusy(true);
    try {
      setGeneral(await action());
      setError(null);
      return true;
    } catch (failure) {
      setError({ target, message: t().failures.command, details: errorMessage(failure) });
      return false;
    } finally {
      setBusy(false);
    }
  };

  // The first notification is what makes the system ask for its permission, so it is sent at once.
  const notify = async (on: boolean) => {
    if ((await change("notify", () => setNotifyReady(on))) && on) {
      sendNotification({ title: "Followgrid", body: t().general.notifyTest });
    }
  };

  function stopRecording() {
    window.removeEventListener("keydown", recordKey, true);
    setRecording(false);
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
      .catch(() => setError({ target: "shortcut", message: t().general.shortcutRefused, details: null }));
  }

  const recordShortcut = () => {
    setError(null);
    setRecording(true);
    window.addEventListener("keydown", recordKey, true);
  };

  onSettled(() => {
    void load();
    // Back from the system settings, where opening at login can be changed too.
    const refresh = () => void load();
    window.addEventListener("focus", refresh);
    return () => {
      window.removeEventListener("focus", refresh);
      window.removeEventListener("keydown", recordKey, true);
    };
  });

  const Problem = (problem: { target: Target }) => (
    <Show when={error()?.target === problem.target ? error() : null}>
      {(current) => (
        <FieldError failure={current()} onRetry={problem.target === "load" ? () => void load() : undefined} />
      )}
    </Show>
  );

  const Toggle = (toggle: { id: string; on: boolean; onChange: (on: boolean) => void }) => (
    <Switch
      checked={toggle.on}
      disabled={busy()}
      aria-labelledby={toggle.id}
      aria-describedby={`${toggle.id}-help`}
      onCheckedChange={toggle.onChange}
     />
  );

  return (
    <div class={PAGE}>
      <Problem target="load" />
      <Section id="general-app" title={t().about.app}>
        <Rows>
          <SettingRow id="language-title" label={t().language.title} help={t().language.hint}>
            <Select
              value={languageChoice()}
              items={languages()}
              labelledBy="language-title"
              describedBy="language-title-help"
              onChange={(value) => setLanguageChoice(value as LanguageChoice)}
            />
          </SettingRow>
          <Show when={general()?.login}>
            {(login) => (
              <SettingRow
                id="login-title"
                label={t().general.login}
                help={login() === "blocked" ? t().general.loginBlocked : t().general.loginText}
                below={<Problem target="login" />}
              >
                <Toggle
                  id="login-title"
                  on={login() === "on"}
                  onChange={(on) => void change("login", () => setLogin(on))}
                />
              </SettingRow>
            )}
          </Show>
        </Rows>
      </Section>
      <Show when={general() && shortcut()}>
        <Section id="general-recording" title={t().popover.recording}>
          <Rows>
            <Show when={shortcut()}>
              {(current) => (
                <SettingRow
                  id="shortcut-title"
                  label={t().general.shortcut}
                  help={
                    recording()
                      ? t().general.shortcutCancel
                      : current().active
                        ? t().general.shortcutText
                        : t().general.shortcutInactive
                  }
                  below={<Problem target="shortcut" />}
                >
                  <Show when={!recording()}>
                    <span class={`flex gap-1 ${current().active ? "" : "opacity-(--opacity-disabled)"}`}>
                      <For each={shortcutKeys(current().accelerator, onMac())}>{(key) => <KeyCap>{key}</KeyCap>}</For>
                    </span>
                  </Show>
                  <Button
                    size="sm"
                    aria-pressed={recording() ? "true" : "false"}
                    aria-describedby="shortcut-title"
                    onClick={() => (recording() ? stopRecording() : recordShortcut())}
                  >
                    {recording() ? t().general.shortcutRecording : t().general.shortcutEdit}
                  </Button>
                </SettingRow>
              )}
            </Show>
            <Show when={general()}>
              {(current) => (
                <SettingRow
                  id="notify-title"
                  label={t().general.notify}
                  help={current().notify_ready ? t().general.notifyOn : t().general.notifyText}
                  below={<Problem target="notify" />}
                >
                  <Toggle id="notify-title" on={current().notify_ready} onChange={(on) => void notify(on)} />
                </SettingRow>
              )}
            </Show>
          </Rows>
        </Section>
      </Show>
    </div>
  );
}
