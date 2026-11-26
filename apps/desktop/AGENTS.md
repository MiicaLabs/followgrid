# AGENTS.md — apps/desktop

Tauri v2 shell (`src-tauri/`) and SolidJS v2 UI (`src/`).

Before using ui-sdk, follow the ui-sdk skill if it is installed, and read `node_modules/@ui-sdk/solid/docs/llms.txt`. To build a new component, also search `node_modules/@ui-sdk/solid/docs/core.md` by heading and read `rendering.md` next to it.

## Desktop conventions

- Window labels are frozen: `popover` (always resident, hidden instead of closed) and `main` (created on demand, destroyed on close).
- Capabilities are split per window in `src-tauri/capabilities/`. The popover gets the minimum; approving or rejecting action cards is only reachable from the `main` window.
- Keep the Rust shell thin: windows, tray, and forwarding to the daemon. Business logic belongs in `followgrid-daemon`.
- The UI talks to the daemon only through `src/ipc.ts` (`dispatch` command and the `followgrid-event` channel), typed with `@followgrid/protocol-ts`. Do not add ad hoc Tauri commands.
- The CSP forbids remote origins and inline scripts. Pages must not use inline `<script>`; keep styles in CSS files.
- Solid 2: JSX is configured with `jsxImportSource: "@solidjs/web"`; use `onSettled` (returning a cleanup) for component lifecycle.
