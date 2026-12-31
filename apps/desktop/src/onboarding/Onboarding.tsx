import { TITLEBAR_DRAG } from "../components/pane";
import { Button } from "../components/Button";
import { t } from "../i18n";
import { createSignal } from "solid-js";
import { getPermissions } from "../ipc";
import { store, stored } from "../storage";
import { AudioPermissions } from "../settings/AudioPermissions";

const DISMISSED_KEY = "followgrid.onboarding-dismissed";

// A webview that cannot read its storage counts as already onboarded, so the shell is never blocked.
const dismissed = () => stored(DISMISSED_KEY, "1") === "1";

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
    store(DISMISSED_KEY, "1");
    props.onDone();
  };
  return (
    <main class="welcome">
      <div class={TITLEBAR_DRAG} data-tauri-drag-region />
      <div class="welcome-body">
        <div class="welcome-column">
          <div>
            <h1 class="text-title" tabindex="-1" ref={(title: HTMLHeadingElement) => setTimeout(() => title.focus())}>
              {t().onboarding.welcome}
            </h1>
            <p class="text-meta text-text-secondary">{t().onboarding.intro}</p>
          </div>
          <AudioPermissions meetingLive={false} onboarding={{ onMicDenied: setMicDenied }} />
        </div>
      </div>
      <footer class="welcome-foot">
        <p class="text-meta text-text-secondary">{t().onboarding.later}</p>
        <Button variant="solid" size="lg" onClick={done}>
          {micDenied() ? t().onboarding.continueWithoutMic : t().onboarding.continue}
        </Button>
      </footer>
    </main>
  );
}
