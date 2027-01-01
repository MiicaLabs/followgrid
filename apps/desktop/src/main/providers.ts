export type Preset = {
  id: string;
  name: string;
  url: string;
  model: string;
  stt: string;
  eu: boolean;
  /** Chat models known when the list was checked; the live list adds to them. Defaults to `[model]`. */
  models?: string[];
  /** Month the models and warnings were checked (YYYY-MM); defaults to 2026-11. */
  checked?: string;
  note?: "mistralTraining" | "googleFree" | "anthropicCompat";
};

/** OpenAI-compatible endpoints with the models recommended when they were last checked (see `checked`). Keep the URLs in step with `PRESET_URLS` in the daemon's `llm.rs`. */
export const presets: Preset[] = [
  {
    id: "mistral",
    name: "Mistral (EU)",
    url: "https://api.eu.mistral.ai/v1",
    model: "mistral-small-2603",
    stt: "",
    eu: true,
    note: "mistralTraining",
  },
  {
    id: "scaleway",
    name: "Scaleway",
    url: "https://api.scaleway.ai/v1",
    model: "mistral-small-3.2-24b-instruct-2506",
    stt: "whisper-large-v3",
    eu: true,
  },
  {
    id: "ovhcloud",
    name: "OVHcloud",
    url: "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1",
    model: "Mistral-Small-3.2-24B-Instruct-2506",
    stt: "whisper-large-v3",
    eu: true,
  },
  // whisper-1 is the OpenAI speech model that returns timed segments.
  { id: "openai", name: "OpenAI", url: "https://api.openai.com/v1", model: "gpt-5-mini", stt: "whisper-1", eu: false },
  // No speech-to-text endpoint is documented for the next two: they summarise only.
  {
    id: "google",
    name: "Google Gemini (AI Studio)",
    url: "https://generativelanguage.googleapis.com/v1beta/openai",
    model: "gemini-3.8-flash",
    models: ["gemini-4-hydrogen", "gemini-4-carbon", "gemini-3.8-flash", "gemini-3.5-flash-lite"],
    stt: "",
    eu: false,
    checked: "2026-12",
    note: "googleFree",
  },
  {
    id: "anthropic",
    name: "Claude (Anthropic)",
    url: "https://api.anthropic.com/v1",
    model: "claude-sonnet-5-5",
    models: ["claude-opus-5-5", "claude-sonnet-5-5", "claude-haiku-5-5"],
    stt: "",
    eu: false,
    checked: "2026-12",
    note: "anthropicCompat",
  },
];

/** The provider's name for a sentence ("Google Gemini"), or the host of a custom endpoint; `null` with no endpoint. */
export function providerLabel(baseUrl: string | null): string | null {
  if (!baseUrl) return null;
  const preset = presets.find((p) => p.url === baseUrl);
  if (preset) return preset.name.replace(/\s*\(.*\)$/, "");
  try {
    return new URL(baseUrl).hostname;
  } catch {
    return null;
  }
}

// Ids of models that do not write chat text: speech synthesis, transcription, embeddings, images, video, music,
// moderation and realtime audio. Providers list them under `/models` next to the chat models.
const NOT_TEXT =
  /(^|[-_./])(tts|audio|transcribe|whisper|embed|embeddings?|image|imagen|dall-e|veo|lyria|music|moderation|realtime|live|aqa)([-_./]|$)/i;

/** Whether a model id can write the summary, judged from its name. */
export const isTextModel = (id: string): boolean => !NOT_TEXT.test(id);
