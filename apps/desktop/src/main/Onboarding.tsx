import { Button } from "@ui-sdk/solid/button";
import { getPermissions } from "../ipc";
import { PermissionOnboarding } from "./PermissionOnboarding";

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

/** First screen: the permission check and audio test, then Continue into the app. */
export function Onboarding(props: { onDone: () => void }) {
  const done = () => {
    try {
      localStorage.setItem(DISMISSED_KEY, "1");
    } catch {
      // The shell opens anyway; the check may show again on the next launch.
    }
    props.onDone();
  };
  return (
    <main class="onboarding">
      <h1>Welcome to Followgrid</h1>
      <p class="hint">
        Followgrid records both sides of a call on this device. Allow the permissions below, then
        test your audio.
      </p>
      <PermissionOnboarding meetingLive={false} />
      <Button data-variant="solid" onClick={done}>
        Continue
      </Button>
    </main>
  );
}
