import type { Warning } from "@followgrid/protocol-ts";

const CAPTURE_SIMULATED = "capture_simulated";

/** Text shown to the user: known codes get fixed wording, others show the daemon's message. */
export function warningText(warning: Warning): string {
  if (warning.code === CAPTURE_SIMULATED) {
    return "Capture simulated: nothing is being recorded from your microphone or system audio.";
  }
  return warning.message;
}
