import type { AiSettingsDto } from "@followgrid/protocol-ts";

/** Where the data goes, as Settings > Informations says it. */
export type PrivacyMode = "local" | "cloud-summary" | "cloud-speech";

/** A server at this Mac's own address: Local Strict lets it through. Same hosts as `is_loopback_url` in followgrid-ai. */
export function onThisMac(url: string | null): boolean {
  try {
    return ["localhost", "127.0.0.1", "[::1]"].includes(new URL(url ?? "").hostname);
  } catch {
    return false;
  }
}

/** What a call sends off this Mac with these settings: its audio, and its transcript with the notes. */
export function sent(settings: AiSettingsDto): { audio: boolean; text: boolean } {
  const away = (url: string | null) => !settings.local_strict && !onThisMac(url);
  return {
    audio: settings.speech_engine === "cloud" && !!settings.stt_base_url && away(settings.stt_base_url),
    text: settings.summary_engine === "cloud" && away(settings.base_url),
  };
}

/** Where a step takes place; `off` when it does not. */
export type Place = "here" | "cloud" | "off";

export function placeOf(settings: AiSettingsDto): { speech: Place; summary: Place } {
  const { audio, text } = sent(settings);
  const place = (engine: string, url: string | null, away: boolean): Place =>
    away ? "cloud" : engine === "local" || (engine === "cloud" && onThisMac(url)) ? "here" : "off";
  return {
    speech: place(settings.speech_engine, settings.stt_base_url, audio),
    summary: place(settings.summary_engine, settings.base_url, text),
  };
}

export function privacyMode(settings: AiSettingsDto): PrivacyMode {
  const { audio, text } = sent(settings);
  return audio ? "cloud-speech" : text ? "cloud-summary" : "local";
}
