import { Editor, type Extensions, type JSONContent } from "@tiptap/core";
import Bold from "@tiptap/extension-bold";
import BulletList from "@tiptap/extension-bullet-list";
import Document from "@tiptap/extension-document";
import Heading from "@tiptap/extension-heading";
import Italic from "@tiptap/extension-italic";
import ListItem from "@tiptap/extension-list-item";
import Paragraph from "@tiptap/extension-paragraph";
import Text from "@tiptap/extension-text";
import { EditorDestroyedError, InvalidDocumentError } from "./errors";
import { toMarkdown } from "./serialize";
import { TimestampCitation } from "./timestamp-citation";

export interface CreateEditorOptions {
  /** Mount point. Omit to run headless (no view attached to the page). */
  element?: HTMLElement;
  content?: JSONContent;
  editable?: boolean;
  onUpdate?: (doc: JSONContent) => void;
}

export const defaultExtensions = (): Extensions => [
  Document,
  Paragraph,
  Text,
  Heading,
  BulletList,
  ListItem,
  Bold,
  Italic,
  TimestampCitation,
];

export class FollowgridEditor {
  #editor: Editor | null;
  #onUpdate: (() => void) | null = null;

  constructor(editor: Editor, onUpdate?: (doc: JSONContent) => void) {
    this.#editor = editor;
    if (onUpdate) {
      this.#onUpdate = () => onUpdate(editor.getJSON());
      editor.on("update", this.#onUpdate);
    }
  }

  get isDestroyed(): boolean {
    return this.#editor === null;
  }

  /** Underlying TipTap editor, for adapters that need the full API. */
  get tiptap(): Editor {
    if (this.#editor === null) throw new EditorDestroyedError();
    return this.#editor;
  }

  getJSON(): JSONContent {
    return this.tiptap.getJSON();
  }

  getMarkdown(): string {
    return toMarkdown(this.getJSON());
  }

  setContent(doc: JSONContent): void {
    const editor = this.tiptap;
    assertValidDocument(editor, doc);
    editor.commands.setContent(doc, { emitUpdate: true });
  }

  /** Idempotent. Every other method throws EditorDestroyedError afterwards. */
  destroy(): void {
    const editor = this.#editor;
    if (editor === null) return;
    this.#editor = null;
    if (this.#onUpdate) editor.off("update", this.#onUpdate);
    this.#onUpdate = null;
    editor.destroy();
  }
}

export function assertValidDocument(editor: Editor, doc: JSONContent): void {
  try {
    editor.schema.nodeFromJSON(doc).check();
  } catch (cause) {
    throw new InvalidDocumentError("Content does not match the editor schema", { cause });
  }
}

export function createEditor(options: CreateEditorOptions = {}): FollowgridEditor {
  const tiptap = new Editor({
    ...(options.element ? { element: options.element } : {}),
    extensions: defaultExtensions(),
    editable: options.editable ?? true,
  });
  const editor = new FollowgridEditor(tiptap, options.onUpdate);
  if (options.content) {
    try {
      assertValidDocument(tiptap, options.content);
      tiptap.commands.setContent(options.content, { emitUpdate: false });
    } catch (error) {
      editor.destroy();
      throw error;
    }
  }
  return editor;
}
