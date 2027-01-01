import type { ActionStateDto } from "@followgrid/protocol-ts";
import { describe, expect, it } from "vitest";
import { actionBannerSummary, contentOf, keepPlace, kindOf, nextWaiting, previewOf, queueRows } from "./actionView";

describe("kindOf", () => {
  it("names the kinds the daemon knows and falls back for others", () => {
    expect(kindOf("gmail_draft").id).toBe("email");
    expect(kindOf("hubspot_note").id).toBe("crm");
    expect(kindOf("linear_issue").id).toBe("task");
    expect(kindOf("webhook").id).toBe("webhook");
    expect(kindOf("something_new").id).toBe("other");
  });
});

describe("previewOf", () => {
  const read = (payload: unknown) => previewOf(JSON.stringify(payload));
  const named = (fields: { key: string; value: string }[]) => fields.map(({ key, value }) => [key, value]);

  it("reads who it goes to, the subject and the text", () => {
    const preview = read({ to: ["claire@example.test", "marc@example.test"], subject: "Suite", body: "Bonjour" });
    expect(preview).toMatchObject({ destination: "claire@example.test, marc@example.test", heading: "Suite", excerpt: "Bonjour", raw: null });
    expect(named(preview.recipients)).toEqual([["to", "claire@example.test, marc@example.test"]]);
  });

  it("lists cc and bcc with the recipients, in reading order", () => {
    const preview = read({ bcc: "c@x.test", subject: "S", cc: ["b@x.test"], to: "a@x.test" });
    expect(named(preview.recipients)).toEqual([["to", "a@x.test"], ["cc", "b@x.test"], ["bcc", "c@x.test"]]);
  });

  it("keeps a URL that comes with a title", () => {
    const preview = read({ title: "Prévenir", url: "https://hooks.example.test" });
    expect(preview.heading).toBe("Prévenir");
    expect(named(preview.fields)).toEqual([["url", "https://hooks.example.test"]]);
  });

  it("keeps a second text key", () => {
    const preview = read({ body: "Un", text: "Deux", subject: "A", title: "B" });
    expect(preview.excerpt).toBe("Un");
    expect(named(preview.fields)).toEqual([["text", "Deux"], ["title", "B"]]);
  });

  it("shows an object in place of a recipient as it is", () => {
    const preview = read({ to: { email: "a@x.test" } });
    expect(preview.destination).toBeNull();
    expect(preview.recipients[0]!.nested).toBe(true);
    expect(preview.recipients[0]!.value).toContain('"email": "a@x.test"');
  });

  it("drops nothing from a list mixing words and objects", () => {
    const preview = read({ to: ["a@x.test", { email: "b@x.test" }] });
    expect(preview.destination).toBeNull();
    expect(preview.recipients[0]!.value).toContain("a@x.test");
    expect(preview.recipients[0]!.value).toContain("b@x.test");
  });

  it("names every other key, whatever it holds", () => {
    const preview = read({ count: 3, urgent: false, extra: { a: [1] }, due_date: null, "": "x" });
    expect(preview.fields.map((field) => field.key)).toEqual(["count", "urgent", "extra", "due_date", ""]);
    expect(named(preview.fields).slice(0, 2)).toEqual([["count", "3"], ["urgent", "false"]]);
    expect(preview.fields[2]!.value).toContain('"a": [');
    expect(preview.fields[3]).toEqual({ key: "due_date", value: "", nested: false });
  });

  it("has nothing to show for an empty payload", () => {
    expect(read({})).toMatchObject({ heading: null, excerpt: null, recipients: [], fields: [], raw: null });
    expect(previewOf("  ").raw).toBeNull();
  });

  it("shows invalid JSON and lists as they are", () => {
    expect(previewOf("not json").raw).toBe("not json");
    expect(previewOf("[1,2]").raw).toBe("[1,2]");
  });

  it("treats hostile text as text", () => {
    const preview = read({ subject: "<img src=x onerror=alert(1)>", to: "a\u202Emoc.x", __proto__x: 1, constructor: "c" });
    expect(preview.heading).toBe("<img src=x onerror=alert(1)>");
    expect(preview.destination).toBe("a[U+202E]moc.x");
    expect(preview.fields.map((field) => field.key)).toContain("constructor");
    expect(previewOf('{"__proto__": "kept"}').fields).toEqual([{ key: "__proto__", value: "kept", nested: false }]);
  });
});

describe("contentOf", () => {
  const card = (payload: object, title = "Relancer Marc") => ({ title, payload_json: JSON.stringify(payload) });

  it("does not list again a destination the line shows", () => {
    const content = contentOf(card({ to: "a@x.test", cc: "b@x.test" }), { text: "À a@x.test", destination: true });
    expect(content.recipients.map((field) => field.key)).toEqual(["cc"]);
    expect(content.empty).toBe(false);
  });

  it("lists it when the line says something else", () => {
    const content = contentOf(card({ to: "a@x.test", subject: "Suite" }), { text: "Suite", destination: false });
    expect(content.recipients.map((field) => field.key)).toEqual(["to"]);
  });

  it("gives the card's title only when nothing else says it", () => {
    const line = { text: "À Marc", destination: true };
    expect(contentOf(card({ to: "Marc" }), line).title).toBe("Relancer Marc");
    expect(contentOf(card({ to: "Marc", subject: "Relancer Marc" }), line).title).toBeNull();
    expect(contentOf(card({}), { text: "Relancer Marc", destination: false }).title).toBeNull();
  });

  it("says when a card holds nothing", () => {
    expect(contentOf(card({}), { text: "Relancer Marc", destination: false }).empty).toBe(true);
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

const row = (id: string, state: ActionStateDto = "pending_review") => ({ id, state });
const ids = (rows: { id: string }[]) => rows.map((card) => card.id);

describe("keepPlace", () => {
  it("leaves a decided card where it was, whatever order the list comes back in", () => {
    const shown = [row("a"), row("b"), row("c")];
    const latest = [row("d"), row("b"), row("c"), row("a", "approved")];
    expect(keepPlace(shown, latest)).toEqual([row("a", "approved"), row("b"), row("c"), row("d")]);
  });

  it("drops a card that is gone", () => {
    expect(ids(keepPlace([row("a"), row("b")], [row("b")]))).toEqual(["b"]);
  });
});

describe("queueRows", () => {
  it("adds only waiting cards, and keeps a shown one once decided", () => {
    const first = queueRows([], [row("a"), row("b", "rejected")]);
    expect(ids(first)).toEqual(["a"]);
    expect(queueRows(first, [row("a", "approved"), row("c"), row("d", "approved")])).toEqual([row("a", "approved"), row("c")]);
  });
});

describe("nextWaiting", () => {
  const cards = [row("a"), row("b", "approved"), row("c"), row("d", "rejected")];

  it("goes down the list, past the decided ones", () => {
    expect(nextWaiting(cards, "a")).toBe("c");
  });

  it("goes back up after the last one", () => {
    expect(nextWaiting(cards, "c")).toBe("a");
  });

  it("says when nothing is left", () => {
    expect(nextWaiting([row("a"), row("b", "approved")], "a")).toBeNull();
  });
});
