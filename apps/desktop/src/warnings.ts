import type { Warning } from "@followgrid/protocol-ts";

const CAPTURE_SIMULATED = "capture_simulated";
const CAPTURE_FALLBACK = "capture_fallback";

/** Text shown to the user: known codes get fixed wording, others show the daemon's message. */
export function warningText(warning: Warning): string {
  if (warning.code === CAPTURE_SIMULATED) {
    return "Capture simulated: nothing is being recorded from your microphone or system audio.";
  }
  if (warning.code === CAPTURE_FALLBACK) {
    return "Audio capture is unavailable on this computer, so this meeting is recording silence.";
  }
  return warning.message;
}
