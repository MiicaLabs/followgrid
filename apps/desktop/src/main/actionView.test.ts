import { describe, expect, it } from "vitest";
import { actionBannerSummary, kindOf, previewOf } from "./actionView";

describe("kindOf", () => {
  it("names the kinds the daemon knows and falls back for others", () => {
    expect(kindOf("gmail_draft")).toEqual({ id: "email", icon: "mail" });
    expect(kindOf("hubspot_note").id).toBe("crm");
    expect(kindOf("linear_issue").icon).toBe("square-check");
    expect(kindOf("webhook").id).toBe("webhook");
    expect(kindOf("something_new")).toEqual({ id: "other", icon: "send" });
  });
});

describe("previewOf", () => {
  it("reads the subject, the body and the destination", () => {
    const preview = previewOf(JSON.stringify({ to: ["claire@example.test", "marc@example.test"], subject: "Suite", body: "Bonjour" }));
    expect(preview).toEqual({ destination: "claire@example.test, marc@example.test", heading: "Suite", excerpt: "Bonjour", raw: null });
  });

  it("accepts the alternative keys", () => {
    const preview = previewOf(JSON.stringify({ title: "Note", content: "Texte", project: "Atelier" }));
    expect(preview).toMatchObject({ heading: "Note", excerpt: "Texte", destination: "Atelier" });
  });

  it("keeps the payload when no known key is there", () => {
    expect(previewOf('{"url":"https://hooks.example.test"}').raw).toContain("hooks.example.test");
  });

  it("keeps text that is not an object, and shows nothing for an empty one", () => {
    expect(previewOf("not json").raw).toBe("not json");
    expect(previewOf("[1,2]").raw).toBe("[1,2]");
    expect(previewOf("{}")).toEqual({ destination: null, heading: null, excerpt: null, raw: null });
  });

  it("ignores values that are not text", () => {
    expect(previewOf('{"subject": 4, "to": []}').heading).toBeNull();
  });
});

describe("actionBannerSummary", () => {
  it("returns zeros for an empty list", () => {
    expect(actionBannerSummary([])).toEqual({ waiting: 0, total: 0, pendingKinds: [] });
  });

  it("counts pending cards and deduplicates their kinds in first-seen order", () => {
    expect(
      actionBannerSummary([
        { state: "pending_review", kind: "gmail_draft" },
        { state: "pending_review", kind: "hubspot_note" },
        { state: "pending_review", kind: "gmail_draft" },
        { state: "pending_review", kind: "linear_issue" },
      ]),
    ).toEqual({ waiting: 4, total: 4, pendingKinds: ["email", "crm", "task"] });
  });

  it("keeps total count when no card is waiting for review", () => {
    expect(
      actionBannerSummary([
        { state: "executed", kind: "gmail_draft" },
        { state: "failed", kind: "webhook" },
      ]),
    ).toEqual({ waiting: 0, total: 2, pendingKinds: [] });
  });

  it("lists only kinds of pending cards when mixed with settled cards", () => {
    expect(
      actionBannerSummary([
        { state: "executed", kind: "gmail_draft" },
        { state: "pending_review", kind: "linear_issue" },
        { state: "rejected", kind: "hubspot_note" },
      ]),
    ).toEqual({ waiting: 1, total: 3, pendingKinds: ["task"] });
  });
});
