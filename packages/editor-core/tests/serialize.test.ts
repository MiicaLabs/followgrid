import { describe, expect, it } from "vitest";
import { toMarkdown, type JSONContent } from "../src";

const text = (t: string, ...marks: string[]): JSONContent => ({
  type: "text",
  text: t,
  ...(marks.length ? { marks: marks.map((type) => ({ type })) } : {}),
});

const doc: JSONContent = {
  type: "doc",
  content: [
    { type: "heading", attrs: { level: 1 }, content: [text("Weekly sync")] },
    {
      type: "paragraph",
      content: [
        text("Agreed on "),
        text("the roadmap", "bold"),
        text(" and "),
        text("local-first scope", "italic"),
        text(" and "),
        text("both", "italic", "bold"),
        text(" at "),
        { type: "timestampCitation", attrs: { meetingId: "m_42", seconds: 754 } },
        text("."),
      ],
    },
    { type: "heading", attrs: { level: 2 }, content: [text("Actions")] },
    {
      type: "bulletList",
      content: [
        {
          type: "listItem",
          content: [
            { type: "paragraph", content: [text("Ship v1 "), { type: "timestampCitation", attrs: { meetingId: "m_42", seconds: 3725 } }] },
            {
              type: "bulletList",
              content: [{ type: "listItem", content: [{ type: "paragraph", content: [text("write docs")] }] }],
            },
          ],
        },
        { type: "listItem", content: [{ type: "paragraph", content: [text("a_b [x] *y*")] }] },
      ],
    },
    { type: "paragraph" },
  ],
};

const golden = `# Weekly sync

Agreed on **the roadmap** and *local-first scope* and ***both*** at [12:34](followgrid://play/m_42?t=754).

## Actions

- Ship v1 [1:02:05](followgrid://play/m_42?t=3725)
  - write docs
- a\\_b \\[x\\] \\*y\\*
`;

describe("toMarkdown", () => {
  it("matches the golden output", () => {
    expect(toMarkdown(doc)).toBe(golden);
  });

  it("is deterministic and mark-order independent", () => {
    expect(toMarkdown(doc)).toBe(toMarkdown(structuredClone(doc)));
    const a = toMarkdown({ type: "doc", content: [{ type: "paragraph", content: [text("x", "bold", "italic")] }] });
    const b = toMarkdown({ type: "doc", content: [{ type: "paragraph", content: [text("x", "italic", "bold")] }] });
    expect(a).toBe(b);
  });

  it("returns an empty string for an empty document", () => {
    expect(toMarkdown({ type: "doc" })).toBe("");
    expect(toMarkdown({ type: "doc", content: [{ type: "paragraph" }] })).toBe("");
  });

  it("refuses to emit a citation with invalid attributes", () => {
    const bad: JSONContent = {
      type: "doc",
      content: [{ type: "paragraph", content: [{ type: "timestampCitation", attrs: { meetingId: "a b", seconds: 1 } }] }],
    };
    expect(() => toMarkdown(bad)).toThrow();
  });
});
