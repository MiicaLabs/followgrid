import type { Warning } from "@followgrid/protocol-ts";
import { t } from "./i18n";

const CAPTURE_SIMULATED = "capture_simulated";
const CAPTURE_FALLBACK = "capture_fallback";
const NO_STT_PROVIDER = "no_stt_provider";

/** Text shown to the user: known codes get fixed wording, others show the daemon's message. */
export function warningText(warning: Warning): string {
  if (warning.code === CAPTURE_SIMULATED) return t().warnings.captureSimulated;
  if (warning.code === CAPTURE_FALLBACK) return t().warnings.captureFallback;
  if (warning.code === NO_STT_PROVIDER) return t().warnings.noSttProvider;
  return warning.message;
}
