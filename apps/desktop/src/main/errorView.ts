/** Which wording a problem gets; the texts live under `problems` in the locales. */
export type ProblemId =
  | "summaryModel"
  | "summaryKey"
  | "summaryRate"
  | "summaryNetwork"
  | "summaryOther"
  | "transcription"
  | "transcriptionKey"
  | "transcriptionRate"
  | "transcriptionNetwork"
  | "noSttProvider"
  | "captureSimulated"
  | "captureFallback"
  | "captureSourceLost"
  | "captureSourceRestored"
  | "captureResume"
  | "audioNotSaved"
  | "indexing"
  | "background"
  | "command";

export interface Problem {
  id: ProblemId;
  /** Where the user can fix it, when the app has a place for that. */
  action: "ai-settings" | null;
  /** The raw message, for the "technical details" disclosure; `null` when it says nothing more. */
  details: string | null;
  /** How it is announced and styled: a failure, or a state worth knowing. */
  tone: "error" | "warning";
}

const KEY = /HTTP 40[13]\b|api key|credential|unauthori[sz]ed|forbidden|keychain|secret store/i;
const RATE = /HTTP 429\b|rate.?limit|quota/i;
const NETWORK = /timed? ?out|timeout|network|connect|dns|unreachable/i;
const MODEL = /HTTP 40[04]\b|model/i;

function summary(message: string): ProblemId {
  if (KEY.test(message)) return "summaryKey";
  if (RATE.test(message)) return "summaryRate";
  if (NETWORK.test(message)) return "summaryNetwork";
  if (MODEL.test(message)) return "summaryModel";
  return "summaryOther";
}

/** Which part of the AI settings the daemon refused, when its message says; `null` otherwise. */
export function settingsProblem(message: string): "url" | "model" | "key" | "keychain" | null {
  if (/invalid (stt_)?base_url/.test(message)) return "url";
  if (/invalid (stt_)?model/.test(message)) return "model";
  if (/invalid api_key/.test(message)) return "key";
  return /keychain|secret store/i.test(message) ? "keychain" : null;
}

function transcription(message: string): ProblemId {
  if (KEY.test(message)) return "transcriptionKey";
  if (RATE.test(message)) return "transcriptionRate";
  if (NETWORK.test(message)) return "transcriptionNetwork";
  return "transcription";
}

const details = (message: string) => (message.trim() === "" ? null : message.trim());

/** A daemon warning, by its code, with the cause read from its message when the code alone does not say. */
export function warningProblem(code: string, message: string): Problem {
  const problem = (id: ProblemId, action: Problem["action"] = null, tone: Problem["tone"] = "error"): Problem => ({
    id,
    action,
    details: details(message),
    tone,
  });
  switch (code) {
    case "summary_failed": {
      const id = summary(message);
      return problem(id, id === "summaryRate" || id === "summaryNetwork" ? null : "ai-settings");
    }
    case "transcription_failed": {
      const id = transcription(message);
      return problem(id, id === "transcriptionRate" || id === "transcriptionNetwork" ? null : "ai-settings");
    }
    case "no_stt_provider":
      return problem("noSttProvider", "ai-settings", "warning");
    case "capture_simulated":
      return problem("captureSimulated", null, "warning");
    case "capture_fallback":
      return problem("captureFallback", null, "warning");
    case "capture_source_lost":
      return problem("captureSourceLost", null, "warning");
    case "capture_source_restored":
      return problem("captureSourceRestored", null, "warning");
    case "capture_resume_failed":
      return problem("captureResume");
    case "audio_not_saved":
      return problem("audioNotSaved");
    case "indexing_failed":
      return problem("indexing", null, "warning");
    default:
      // Power, network and maintenance watchers, and codes this build does not know yet.
      return problem("background", null, "warning");
  }
}

/** A command that failed: the app did not do what was asked. */
export const commandProblem = (message: string): Problem => ({
  id: "command",
  action: null,
  details: details(message),
  tone: "error",
});
