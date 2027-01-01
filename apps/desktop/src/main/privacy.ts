import type { AiSettingsDto } from "@followgrid/protocol-ts";
import type { PrivacyMode } from "../components/Sidebar";

/** A server at this Mac's own address: Local Strict lets it through. Same hosts as `is_loopback_url` in followgrid-ai. */
function onThisMac(url: string | null): boolean {
  try {
    return ["localhost", "127.0.0.1", "[::1]"].includes(new URL(url ?? "").hostname);
  } catch {
    return false;
  }
}

/** What a call sends off this Mac with these settings: its audio, and its transcript with the notes. */
export function sent(settings: AiSettingsDto): { audio: boolean; text: boolean } {
  const away = !settings.local_strict && !onThisMac(settings.base_url);
  return { audio: away && settings.speech_engine === "cloud", text: away && settings.summary_engine === "cloud" };
}

export function privacyMode(settings: AiSettingsDto): PrivacyMode {
  const { audio, text } = sent(settings);
  return audio ? "cloud-speech" : text ? "cloud-summary" : "local";
}
