import { describe, expect, it } from "vitest";
import { isTextModel, providerLabel, providerOfHost, retirement, speechPresets, timedByPassage } from "./providers";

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

describe("providerOfHost", () => {
  it("names the provider a transcript came from, or its host", () => {
    expect(providerOfHost("generativelanguage.googleapis.com")).toBe("Google Gemini");
    expect(providerOfHost("llm.example.test")).toBe("llm.example.test");
  });
});

describe("isTextModel", () => {
  it("keeps chat models", () => {
    for (const id of ["gemini-3.8-flash", "gemini-3.5-flash-lite", "gpt-5-mini", "mistral-small-2603", "claude-sonnet-5-5", "gemini-3-pro-preview", "openai/gpt-oss-120b", "mistral-small-3.2-24b-instruct-2506", "codestral-2508"]) {
      expect(isTextModel(id)).toBe(true);
    }
  });

  it("drops the models that do not write a summary", () => {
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
      "gemini-nano-banana-3",
      "gemini-omni-1.2-flash",
      "gemini-robotics-er-2-preview",
      "gemini-live-1",
      "gemini-2.5-computer-use-preview-10-2025",
      "deep-research-max-preview-04-2026",
      "antigravity-preview-09-2026",
      "canopylabs/orpheus-v1-english",
      "meta-llama/llama-prompt-guard-2-22m",
      "openai/gpt-oss-safeguard-20b",
      "bge-multilingual-gemma2",
      "qwen3-embedding-8b",
      "mistral-ocr-latest",
      "gpt-5.1-codex",
      "gpt-5-pro",
      "sora-2",
    ]) {
      expect(isTextModel(id)).toBe(false);
    }
  });
});

describe("transcription providers", () => {
  it("lists the ones with a transcription call, EU first, each with its default model", () => {
    expect(speechPresets.map((p) => [p.id, p.model])).toEqual([
      ["ovhcloud", "whisper-large-v3"],
      ["mistral", "voxtral-mini-transcribe-latest"],
      ["scaleway", "whisper-large-v3"],
      ["groq", "whisper-large-v3-turbo"],
      ["openai", "gpt-transcribe"],
      ["google", "gemini-transcribe-1"],
    ]);
  });

  it("dates the OpenAI models being retired and says who times by passage only", () => {
    const openai = "https://api.openai.com/v1";
    expect(retirement(openai, "whisper-1")).toBe("2027-02-26");
    expect(retirement(openai, "gpt-transcribe")).toBeUndefined();
    expect(retirement("https://llm.example.test/v1", "whisper-1")).toBeUndefined();
    expect(timedByPassage(openai, "gpt-transcribe")).toBe(true);
    expect(timedByPassage(openai, "whisper-1")).toBe(false);
    expect(timedByPassage("https://api.scaleway.ai/v1", "whisper-large-v3")).toBe(true);
    expect(timedByPassage("https://api.groq.com/openai/v1", "whisper-large-v3")).toBe(false);
  });
});
