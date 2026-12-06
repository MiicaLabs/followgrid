import { describe, expect, it } from "vitest";
import { kindOf, previewOf } from "./actionView";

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
