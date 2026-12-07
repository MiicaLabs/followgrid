import { describe, expect, it } from "vitest";
import { commandProblem, warningProblem } from "./errorView";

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
