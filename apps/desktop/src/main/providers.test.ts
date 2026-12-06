import { describe, expect, it } from "vitest";
import { providerLabel } from "./providers";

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
