import { describe, expect, it } from "vitest";
import { isTextModel, providerLabel } from "./providers";

describe("providerLabel", () => {
  it("names a preset without its parenthesis", () => {
    expect(providerLabel("https://generativelanguage.googleapis.com/v1beta/openai")).toBe("Google Gemini");
    expect(providerLabel("https://api.eu.mistral.ai/v1")).toBe("Mistral");
  });

  it("falls back to the host of a custom endpoint and to nothing", () => {
    expect(providerLabel("https://llm.example.test/v1")).toBe("llm.example.test");
    expect(providerLabel("not a url")).toBeNull();
    expect(providerLabel(null)).toBeNull();
  });
});

describe("isTextModel", () => {
  it("keeps chat models", () => {
    for (const id of ["gemini-3.8-flash", "gemini-3.5-flash-lite", "gpt-5-mini", "mistral-small-2603", "claude-sonnet-5-5"]) {
      expect(isTextModel(id)).toBe(true);
    }
  });

  it("drops speech, transcription, embedding, image and realtime models", () => {
    for (const id of [
      "gemini-3.8-flash-lite-tts",
      "gpt-4o-mini-transcribe",
      "whisper-1",
      "text-embedding-3-small",
      "gemini-embedding-001",
      "mistral-embed",
      "gemini-2.5-flash-image",
      "imagen-4.0-generate",
      "gpt-4o-audio-preview",
      "gemini-2.0-flash-live-001",
      "omni-moderation-latest",
    ]) {
      expect(isTextModel(id)).toBe(false);
    }
  });
});
