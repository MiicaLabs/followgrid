import { AudioOrb } from "../components/AudioOrb";
import { TITLEBAR_DRAG } from "../components/pane";
import { Button } from "../components/Button";
import { t } from "../i18n";
import { createSignal, Show } from "solid-js";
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
  const short = window.innerHeight < 800;
  const done = () => {
    store(DISMISSED_KEY, "1");
    props.onDone();
  };
  return (
    <main class="flex h-screen flex-col overflow-y-auto bg-surface-canvas px-10 pt-14">
      <div class={TITLEBAR_DRAG} data-tauri-drag-region />
      <div class="m-auto flex w-full max-w-195 flex-col items-center">
        {/* At the window's default height it is smaller, and leaves its room to the warnings. */}
        <Show when={!short || !micDenied()}>
          <AudioOrb share={50} size={short ? 72 : 110} />
        </Show>
        <h1
          class="mt-5 text-center text-display"
          tabindex="-1"
          ref={(title: HTMLHeadingElement) => setTimeout(() => title.focus())}
        >
          {t().onboarding.welcome}
        </h1>
        <p class="mt-2 mb-7 text-center text-lead">{t().onboarding.intro}</p>
        <div class="w-full">
          <AudioPermissions meetingLive={false} onboarding={{ onMicDenied: setMicDenied }} />
        </div>
        {/* The way on stays in view when a warning makes the page longer than the window. */}
        <footer class="sticky bottom-0 flex w-full flex-col items-center gap-3 bg-surface-canvas pt-5 pb-7">
          <Button variant={micDenied() ? "outline" : "solid"} size="lg" onClick={done}>
            {micDenied() ? t().onboarding.continueWithoutMic : t().onboarding.continue}
          </Button>
          <p class="text-meta text-text-muted">{t().onboarding.later}</p>
        </footer>
      </div>
    </main>
  );
}
