export type Preset = {
  id: string;
  name: string;
  url: string;
  model: string;
  /** Models that transcribe an uploaded recording, the default first; none when the provider has no such call. */
  speech?: string[];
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
    speech: ["voxtral-mini-transcribe-latest", "voxtral-mini-transcribe-3-0", "voxtral-small-transcribe-3-0"],
    eu: true,
    note: "mistralTraining",
  },
  {
    id: "scaleway",
    name: "Scaleway",
    url: "https://api.scaleway.ai/v1",
    model: "mistral-small-3.2-24b-instruct-2506",
    speech: ["whisper-large-v3"],
    eu: true,
  },
  {
    id: "ovhcloud",
    name: "OVHcloud",
    url: "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1",
    model: "Mistral-Small-3.2-24B-Instruct-2506",
    speech: ["whisper-large-v3", "whisper-large-v3-turbo"],
    eu: true,
  },
  { id: "openai", name: "OpenAI", url: "https://api.openai.com/v1", model: "gpt-5-mini", speech: ["gpt-transcribe"], eu: false },
  {
    id: "groq",
    name: "Groq",
    url: "https://api.groq.com/openai/v1",
    model: "openai/gpt-oss-120b",
    models: ["openai/gpt-oss-120b", "openai/gpt-oss-20b"],
    speech: ["whisper-large-v3-turbo", "whisper-large-v3"],
    eu: false,
    checked: "2026-12",
  },
  {
    id: "google",
    name: "Google Gemini (AI Studio)",
    url: "https://generativelanguage.googleapis.com/v1beta/openai",
    model: "gemini-3.8-flash",
    models: ["gemini-4-hydrogen", "gemini-4-carbon", "gemini-3.8-flash", "gemini-3.5-flash-lite"],
    speech: ["gemini-transcribe-1"],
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
    eu: false,
    checked: "2026-12",
    note: "anthropicCompat",
  },
];

/** The presets that transcribe, EU ones first, shaped like `presets` with the speech models in place of the chat ones. */
export const speechPresets: Preset[] = ["ovhcloud", "mistral", "scaleway", "groq", "openai", "google"].map((id) => {
  const preset = presets.find((p) => p.id === id)!;
  return { ...preset, model: preset.speech![0]!, models: preset.speech!, checked: "2026-12" };
});

const host = (url: string): string => {
  try {
    return new URL(url).hostname;
  } catch {
    return "";
  }
};

const OPENAI = ["api.openai.com", "eu.api.openai.com"];

// OpenAI's announced shutdown dates: https://developers.openai.com/api/docs/deprecations
const RETIRING: Record<string, string> = {
  "whisper-1": "2027-02-26",
  "gpt-4o-transcribe": "2027-02-26",
  "gpt-4o-mini-transcribe": "2027-02-26",
  "gpt-4o-mini-transcribe-2025-12-15": "2027-02-26",
  "gpt-4o-transcribe-diarize": "2027-02-26",
  "gpt-4o-mini-transcribe-2025-03-20": "2027-01-20",
};

/** The day a saved speech model stops working, when the provider has said so. */
export const retirement = (url: string, model: string): string | undefined =>
  OPENAI.includes(host(url)) ? RETIRING[model] : undefined;

/** Whether the reply carries no times, so each line is placed by its passage of about 30 s. */
export const timedByPassage = (url: string, model: string): boolean =>
  host(url) === "api.scaleway.ai" || (OPENAI.includes(host(url)) && !model.startsWith("whisper"));

/** The provider's name when only its host was kept, or the host itself. */
export const providerOfHost = (name: string): string =>
  providerLabel(presets.find((preset) => host(preset.url) === name)?.url ?? null) ?? name;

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

// Ids of models that do not write chat text. Providers list them under `/models` next to the chat models:
// voice and transcription, embeddings and ranking, images and video, music, safety filters, robots and
// screen control, document reading, and agents or code models without a chat call.
const NOT_TEXT = new RegExp(
  `(^|[-_./])(${[
    "tts|audio|transcribe|whisper|realtime|live|orpheus",
    "embed|embeddings?|bge|rerank(er)?|aqa",
    "image|imagen|dall-e|nano-banana|flux|diffusion|veo|sora|gemini-omni",
    "lyria|music",
    "moderation|\\w*guard",
    "robotics|computer-use",
    "ocr",
    "deep-research|antigravity|codex|gpt-3\\.5-turbo-instruct|gpt-\\d+(\\.\\d+)?-pro",
  ].join("|")})([-_./]|$)`,
  "i",
);

/** Whether a model id can write the summary, judged from its name. */
export const isTextModel = (id: string): boolean => !NOT_TEXT.test(id);
