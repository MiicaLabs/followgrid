import type { AiSettingsDto } from "@followgrid/protocol-ts";
import { describe, expect, it } from "vitest";
import { placeOf, privacyMode, sent } from "./privacy";

const cloud: AiSettingsDto = {
  speech_engine: "cloud",
  summary_engine: "cloud",
  summary_language: "auto",
  local_strict: false,
  base_url: "https://api.example.com/v1",
  model: "m",
  stt_base_url: "https://stt.example.com/v1",
  stt_model: "s",
  key_stored: true,
  stt_key_stored: true,
};

describe("what leaves this Mac", () => {
  it("follows the chosen engines", () => {
    expect(sent(cloud)).toEqual({ audio: true, text: true });
    expect(privacyMode(cloud)).toBe("cloud-speech");
    expect(sent({ ...cloud, speech_engine: "local" })).toEqual({ audio: false, text: true });
    expect(privacyMode({ ...cloud, speech_engine: "local" })).toBe("cloud-summary");
    expect(sent({ ...cloud, summary_engine: "off" })).toEqual({ audio: true, text: false });
    expect(privacyMode({ ...cloud, speech_engine: "off", summary_engine: "off" })).toBe("local");
  });

  it("is nothing under Local Strict or with a server at this Mac's address", () => {
    expect(privacyMode({ ...cloud, local_strict: true })).toBe("local");
    for (const url of ["http://localhost:11434/v1", "http://127.0.0.1/v1", "http://[::1]:8080/v1"])
      expect(privacyMode({ ...cloud, base_url: url, stt_base_url: url })).toBe("local");
    expect(privacyMode({ ...cloud, stt_base_url: "http://localhost.example.com/v1" })).toBe("cloud-speech");
  });

  it("judges each step by its own endpoint", () => {
    const here = "http://localhost:11434/v1";
    expect(sent({ ...cloud, base_url: here })).toEqual({ audio: true, text: false });
    expect(sent({ ...cloud, stt_base_url: here })).toEqual({ audio: false, text: true });
    // Cloud transcription with no provider picked sends no audio.
    expect(sent({ ...cloud, stt_base_url: null })).toEqual({ audio: false, text: true });
  });

  it("places each step", () => {
    expect(placeOf(cloud)).toEqual({ speech: "cloud", summary: "cloud" });
    expect(placeOf({ ...cloud, speech_engine: "local", summary_engine: "off" })).toEqual({ speech: "here", summary: "off" });
    // Local Strict blocks a provider, so its step does not happen; a server on this Mac still answers.
    expect(placeOf({ ...cloud, local_strict: true, base_url: "http://localhost:11434/v1" })).toEqual({
      speech: "off",
      summary: "here",
    });
  });
});
