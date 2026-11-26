# @followgrid/editor-core

Framework-agnostic note editor core built on TipTap/ProseMirror. No UI
framework bindings: mount it on any DOM element or run it headless.

- Schema: document, paragraph, text, heading, bullet list, bold, italic and the
  `timestampCitation` inline atom (`meetingId`, `seconds`).
- Citations render as `<a href="followgrid://play/<meetingId>?t=<seconds>">`.
  `buildPlayLink` and `parsePlayLink` validate the id (`[A-Za-z0-9_-]{1,64}`) and
  the offset (non-negative integer).
- `toMarkdown` is a small deterministic serializer; citations become
  `[mm:ss](followgrid://play/<id>?t=<sec>)` (`h:mm:ss` past one hour).
- `destroy()` is idempotent; any later call throws `EditorDestroyedError`.

```ts
import { createEditor, fromJSON, toJSON, toMarkdown } from "@followgrid/editor-core";

const editor = createEditor({
  element: document.querySelector("#editor")!,
  content: { type: "doc", content: [{ type: "paragraph" }] },
  onUpdate: (doc) => save(doc),
});

fromJSON(editor, savedDoc);
const markdown = toMarkdown(toJSON(editor));
editor.destroy();
```

The package exports its TypeScript sources directly, so consumers need a
bundler that compiles TypeScript (for example Vite).

## Scripts

```sh
pnpm --filter @followgrid/editor-core typecheck
pnpm --filter @followgrid/editor-core test
```
