import { generateHTML, generateJSON } from "@tiptap/core";
import { describe, expect, it, vi } from "vitest";
import {
  createEditor,
  defaultExtensions,
  EditorDestroyedError,
  fromJSON,
  InvalidDocumentError,
  toJSON,
  toMarkdown,
  type JSONContent,
} from "../src";

const sample: JSONContent = {
  type: "doc",
  content: [
    { type: "heading", attrs: { level: 2 }, content: [{ type: "text", text: "Notes" }] },
    {
      type: "paragraph",
      content: [
        { type: "text", text: "see " },
        { type: "timestampCitation", attrs: { meetingId: "abc-1", seconds: 61 } },
        { type: "text", text: " now", marks: [{ type: "bold" }] },
      ],
    },
  ],
};

describe("timestampCitation node", () => {
  it("renders as an anchor with a play link", () => {
    const html = generateHTML(sample, defaultExtensions());
    expect(html).toContain('href="followgrid://play/abc-1?t=61"');
    expect(html).toContain(">01:01</a>");
  });

  it("parses back from the anchor", () => {
    const html = '<p>x <a href="followgrid://play/abc-1?t=61">01:01</a></p>';
    const json = generateJSON(html, defaultExtensions());
    expect(json.content?.[0]?.content?.[1]).toEqual({
      type: "timestampCitation",
      attrs: { meetingId: "abc-1", seconds: 61 },
    });
  });

  it("does not turn malformed links into citations", () => {
    const html = '<p><a href="followgrid://play/abc?t=-3">x</a></p>';
    const json = generateJSON(html, defaultExtensions());
    expect(JSON.stringify(json)).not.toContain("timestampCitation");
  });

  it("roundtrips through HTML", () => {
    const json = generateJSON(generateHTML(sample, defaultExtensions()), defaultExtensions());
    expect(json).toEqual(sample);
  });
});

describe("FollowgridEditor", () => {
  it("roundtrips JSON", () => {
    const editor = createEditor({ content: sample });
    expect(toJSON(editor)).toEqual(sample);
    const other = createEditor();
    fromJSON(other, toJSON(editor));
    expect(toJSON(other)).toEqual(sample);
    expect(toMarkdown(toJSON(other))).toBe(
      "## Notes\n\nsee [01:01](followgrid://play/abc-1?t=61) **now**\n",
    );
    editor.destroy();
    other.destroy();
  });

  it("rejects content that does not match the schema", () => {
    expect(() => createEditor({ content: { type: "doc", content: [{ type: "nope" }] } })).toThrow(
      InvalidDocumentError,
    );
    const editor = createEditor();
    expect(() => fromJSON(editor, { type: "doc", content: [{ type: "nope" }] })).toThrow(InvalidDocumentError);
    editor.destroy();
  });

  it("calls onUpdate when content changes", () => {
    const onUpdate = vi.fn();
    const editor = createEditor({ onUpdate });
    fromJSON(editor, sample);
    expect(onUpdate).toHaveBeenCalledTimes(1);
    expect(onUpdate).toHaveBeenCalledWith(sample);
    editor.destroy();
  });

  it("mounts on an element", () => {
    const element = document.createElement("div");
    const editor = createEditor({ element, content: sample });
    expect(element.querySelector("a[href='followgrid://play/abc-1?t=61']")).not.toBeNull();
    editor.destroy();
  });

  it("destroy is idempotent and later calls throw", () => {
    const onUpdate = vi.fn();
    const editor = createEditor({ content: sample, onUpdate });
    const tiptap = editor.tiptap;
    editor.destroy();
    expect(() => editor.destroy()).not.toThrow();
    expect(editor.isDestroyed).toBe(true);
    expect(tiptap.isDestroyed).toBe(true);
    expect(() => editor.getJSON()).toThrow(EditorDestroyedError);
    expect(() => editor.getMarkdown()).toThrow(EditorDestroyedError);
    expect(() => editor.setContent(sample)).toThrow(EditorDestroyedError);
    expect(() => editor.tiptap).toThrow(EditorDestroyedError);
    expect(() => toJSON(editor)).toThrow(EditorDestroyedError);
    expect(() => fromJSON(editor, sample)).toThrow(EditorDestroyedError);
    expect(onUpdate).not.toHaveBeenCalled();
  });
});
