import type { JSONContent } from "@tiptap/core";
import type { FollowgridEditor } from "./editor";
import { buildPlayLink, formatTimestamp } from "./play-link";

export function toJSON(editor: FollowgridEditor): JSONContent {
  return editor.getJSON();
}

/** Replaces the editor content after validating it against the schema. */
export function fromJSON(editor: FollowgridEditor, doc: JSONContent): void {
  editor.setContent(doc);
}

// Characters that would otherwise be read as inline Markdown syntax.
const ESCAPE = /[\\`*_[\]<]/g;

function renderText(node: JSONContent): string {
  const raw = node.text ?? "";
  const types = new Set((node.marks ?? []).map((m) => m.type));
  // Emphasis delimiters hugging whitespace are not valid Markdown, so keep spaces outside them.
  const [, lead = "", core = "", trail = ""] = /^(\s*)([\s\S]*?)(\s*)$/.exec(raw) ?? [];
  if (core === "") return raw;
  let out = core.replace(ESCAPE, "\\$&");
  // Fixed order keeps output deterministic regardless of mark order in the source JSON.
  if (types.has("italic")) out = `*${out}*`;
  if (types.has("bold")) out = `**${out}**`;
  return lead + out + trail;
}

function renderCitation(node: JSONContent): string {
  const meetingId = node.attrs?.["meetingId"] as string;
  const seconds = node.attrs?.["seconds"] as number;
  return `[${formatTimestamp(seconds)}](${buildPlayLink(meetingId, seconds)})`;
}

function renderInline(nodes: JSONContent[] | undefined): string {
  return (nodes ?? [])
    .map((node) => {
      if (node.type === "text") return renderText(node);
      if (node.type === "timestampCitation") return renderCitation(node);
      return renderInline(node.content);
    })
    .join("");
}

function indentContinuation(block: string, prefix: string, indent: string): string {
  return block
    .split("\n")
    .map((line, i) => (i === 0 ? prefix + line : line === "" ? line : indent + line))
    .join("\n");
}

function renderListItem(item: JSONContent): string {
  let body = "";
  for (const child of item.content ?? []) {
    const block = renderBlock(child);
    if (block === "") continue;
    // Nested lists stay tight; other blocks inside an item are separated by a blank line.
    if (body !== "") body += child.type === "bulletList" ? "\n" : "\n\n";
    body += block;
  }
  return indentContinuation(body, "- ", "  ");
}

function renderBlock(node: JSONContent): string {
  switch (node.type) {
    case "paragraph":
      return renderInline(node.content);
    case "heading": {
      const level = Math.min(Math.max(Number(node.attrs?.["level"] ?? 1), 1), 6);
      return `${"#".repeat(level)} ${renderInline(node.content)}`;
    }
    case "bulletList":
      return (node.content ?? []).map(renderListItem).join("\n");
    default:
      // Unknown containers degrade to their content rather than failing the export.
      return renderBlocks(node.content);
  }
}

function renderBlocks(nodes: JSONContent[] | undefined): string {
  return (nodes ?? [])
    .map(renderBlock)
    .filter((b) => b.trim() !== "")
    .join("\n\n");
}

/** Deterministic, Obsidian-friendly Markdown; output ends with a single newline unless empty. */
export function toMarkdown(doc: JSONContent): string {
  const body = renderBlocks(doc.content);
  return body === "" ? "" : `${body}\n`;
}
