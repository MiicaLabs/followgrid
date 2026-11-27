# Followgrid desktop

Tauri v2 shell (`src-tauri/`) and SolidJS v2 UI (`src/`). The shell hosts the resident
`followgrid-daemon` in-process; the UI talks to it through a single `dispatch` command
and the `followgrid-event` channel (see `src/ipc.ts`).

## Develop

```sh
pnpm install
pnpm --filter desktop tauri dev
pnpm --filter desktop typecheck
pnpm --filter desktop build
```

## Design system

Colours, type, spacing, radii and shadows come from `@followgrid/design-tokens`,
loaded in `src/styles.css`. `src/components.css` styles the ui-sdk parts the app uses.
Both follow the system light or dark theme.

While the dev server runs, `http://localhost:1420/gallery.html` shows every token and
component with sample data, and the real popover and main window views. The page is
not an entry of the production build.

## Windows

- `popover`: created at startup, hidden instead of closed, shown from the tray.
- `main`: created on demand from the tray menu and destroyed when closed.

Each window has its own capability file in `src-tauri/capabilities/`, and the shell
only accepts review and search commands from `main`.

## Deep links

The `followgrid://` scheme is reserved but not wired yet: the deep-link plugin is
not part of this app, so `followgrid://play/<meeting>?t=<seconds>` links in notes are
not handled by the OS integration.
