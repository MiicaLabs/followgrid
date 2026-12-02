import type { Warning } from "@followgrid/protocol-ts";
import { t } from "./i18n";

const CAPTURE_SIMULATED = "capture_simulated";
const CAPTURE_FALLBACK = "capture_fallback";

/** Text shown to the user: known codes get fixed wording, others show the daemon's message. */
export function warningText(warning: Warning): string {
  if (warning.code === CAPTURE_SIMULATED) return t().warnings.captureSimulated;
  if (warning.code === CAPTURE_FALLBACK) return t().warnings.captureFallback;
  return warning.message;
}
