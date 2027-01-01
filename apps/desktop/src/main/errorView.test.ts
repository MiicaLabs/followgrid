import { describe, expect, it } from "vitest";
import { byImportance, commandProblem, settingsProblem, warningProblem } from "./errorView";

describe("warningProblem", () => {
  it("names the cause of a summary failure from the provider's status", () => {
    const failed = (message: string) => warningProblem("summary_failed", message);
    expect(failed("the summary could not be written: erreur de fournisseur : provider returned HTTP 400:")).toMatchObject({
      id: "summaryModel",
      action: "ai-settings",
    });
    expect(failed("provider returned HTTP 401: invalid api key").id).toBe("summaryKey");
    expect(failed("no API key available: secret store failure").id).toBe("summaryKey");
    expect(failed("provider returned HTTP 429")).toMatchObject({ id: "summaryRate", action: null });
    expect(failed("request timed out")).toMatchObject({ id: "summaryNetwork", action: null });
    expect(failed("something odd").id).toBe("summaryOther");
  });

  it("names the cause of a failed transcription", () => {
    const failed = (message: string) => warningProblem("transcription_failed", message);
    expect(failed("provider rejected the credentials (HTTP 401)").id).toBe("transcriptionKey");
    expect(failed("no API key available: none stored").id).toBe("transcriptionKey");
    expect(failed("provider rate limit reached")).toMatchObject({ id: "transcriptionRate", action: null });
    expect(failed("request timed out")).toMatchObject({ id: "transcriptionNetwork", action: null });
    expect(failed("provider returned HTTP 400: unsupported format")).toMatchObject({
      id: "transcription",
      action: "ai-settings",
    });
  });

  it("keeps the raw message as details and words known codes", () => {
    expect(warningProblem("no_stt_provider", "")).toEqual({
      id: "noSttProvider",
      action: "ai-settings",
      details: null,
      tone: "warning",
    });
    expect(warningProblem("power_events_unavailable", " io error ")).toMatchObject({ id: "background", details: "io error" });
  });
});

describe("commandProblem", () => {
  it("is an error carrying the message", () => {
    expect(commandProblem("not allowed")).toEqual({ id: "command", action: null, details: "not allowed", tone: "error" });
  });
});

describe("settingsProblem", () => {
  it("reads which value or store the daemon refused", () => {
    expect(settingsProblem("invalid stt_base_url: must be an https URL")).toBe("url");
    expect(settingsProblem("invalid model: must be 1 to 200 characters")).toBe("model");
    expect(settingsProblem("invalid api_key: must be 1 to 4096 characters")).toBe("key");
    expect(settingsProblem("secret store failure: locked")).toBe("keychain");
    expect(settingsProblem("something else")).toBeNull();
  });
});

describe("byImportance", () => {
  // Newest first, as the queue hands them over.
  const queue = ["info", "success", "warning", "error"].flatMap((type, at) => [
    { id: `${type}-new`, type, order: 0 },
    { id: `${type}-old`, type, order: at },
  ]);
  const ids = (held?: string) => byImportance(queue, held).map((message) => message.id);

  it("puts errors first, then warnings, successes and information, the newest first within a kind", () => {
    expect(ids().slice(0, 4)).toEqual(["error-new", "error-old", "warning-new", "warning-old"]);
    expect(ids().slice(4)).toEqual(["success-new", "success-old", "info-new", "info-old"]);
  });

  it("keeps the message the keyboard is on in front, and orders the rest after it", () => {
    expect(ids("info-old")[0]).toBe("info-old");
    const orders = byImportance(queue).map((message) => message.order);
    expect(orders).toEqual([...orders].sort((a, b) => b - a));
  });
});
