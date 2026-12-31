import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { createSignal } from "solid-js";
import { getPermissions } from "../ipc";
import { PermissionOnboarding } from "../settings/Permissions";

const DISMISSED_KEY = "followgrid.onboarding-dismissed";

// A webview that cannot read its storage counts as already onboarded, so the shell is never blocked.
const dismissed = () => {
  try {
    return localStorage.getItem(DISMISSED_KEY) === "1";
  } catch {
    return true;
  }
};

/** True on a launch where the user has not continued past the permission check and one is missing. */
export async function needsOnboarding(): Promise<boolean> {
  if (dismissed()) return false;
  try {
    return (await getPermissions()).some((permission) => permission.status !== "granted");
  } catch {
    return false;
  }
}

/** First screen: the two permissions and the audio test, then Continue into the app. */
export function Onboarding(props: { onDone: () => void }) {
  const [micDenied, setMicDenied] = createSignal(false);
  const done = () => {
    try {
      localStorage.setItem(DISMISSED_KEY, "1");
    } catch {
      // The shell opens anyway; the check may show again on the next launch.
    }
    props.onDone();
  };
  return (
    <main class="welcome">
      <div class="titlebar-drag" data-tauri-drag-region />
      <div class="welcome-body">
        <div class="welcome-column">
          <div>
            <h1 tabindex="-1" ref={(title: HTMLHeadingElement) => setTimeout(() => title.focus())}>
              {t().onboarding.welcome}
            </h1>
            <p class="hint">{t().onboarding.intro}</p>
          </div>
          <PermissionOnboarding meetingLive={false} onboarding={{ onMicDenied: setMicDenied }} />
        </div>
      </div>
      <footer class="welcome-foot">
        <p class="hint">{t().onboarding.later}</p>
        <Button data-variant="solid" data-size="lg" onClick={done}>
          {micDenied() ? t().onboarding.continueWithoutMic : t().onboarding.continue}
        </Button>
      </footer>
    </main>
  );
}
