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

## Check audio capture by hand (macOS)

macOS 14.2 or later records the microphone as `me` and the system output as `others`.
Older versions, and platforms without a backend, record silence and show the
`capture_fallback` warning in the popover and the main window.

1. Start the app (`pnpm --filter desktop tauri dev`) and start a meeting from the popover.
2. The first meeting triggers two prompts: microphone access and "System Audio
   Recording". Allow both. macOS does not report a refusal as an error: the stream
   just delivers silence, so a refused permission looks like a recording of silence.
3. Play some audio and talk. Both halves of the popover waveform should move: my voice
   above the line, system audio below.
4. Device changes: while recording, switch the output device, then the input device, in
   System Settings > Sound. Both halves of the waveform should keep moving with no notice. Unplug a
   headset that is the default input: a "microphone was lost" notice appears and the
   system half of the waveform keeps moving. Plug it back in: within a second or two a "microphone is
   recording again" notice replaces it.
5. Saved audio: record a meeting of about a minute with sound on both sides, then stop it.
   Open `followgrid.db` in the data directory and run
   `SELECT start_ms, end_ms, size_bytes, codec FROM audio_blobs;`. Rows are `pcm_s16le`,
   about 30 s each, and each `start_ms` equals the previous `end_ms`. The `blobs/` folder
   grows by roughly 5.8 MB per minute. Deleting the meeting empties both.
6. Retention: open Settings > Audio in the main window, choose
   "Delete once the transcript is ready", save, then record and stop a short meeting. The
   `audio_blobs` query returns no rows and the `blobs/` files are gone. Set "For a number of
   days" to 1 and record another: its audio stays until a day after it ended, then is removed
   by the hourly pass (or at the next start).
7. Permission panel: open Settings > Permissions in the main window. The microphone row reads Granted, Denied or Not asked yet to match System Settings >
   Privacy & Security > Microphone; the system audio row reads "Confirmed by the test below"
   (macOS has no public query for it). Click "Start test" while audio plays and you talk: both
   meters move and each gains "Working". Turn the microphone off in System Settings, come back
   to the app: the row reads Denied without a restart and "Open settings" opens the pane. The
   test button is disabled while a meeting records.

An unbundled dev build is attributed to the app that launched it (Terminal, iTerm, an
IDE). That app is the one macOS asks, and it must declare `NSAudioCaptureUsageDescription`
in its own `Info.plist`, otherwise macOS refuses the system-audio request without
showing a prompt. If no prompt appears, launch the dev build from a terminal app that has
the entry. A bundled build uses the app's own `Info.plist` and entitlements.

The hardware tests that need these permissions are ignored by default:

```sh
cargo test -p followgrid-audio -- --ignored
```

## Check the main window by hand

1. First launch: clear the webview's storage (or use a fresh profile) with a permission not
   granted. The first screen is "Welcome to Followgrid" with the permission check and a
   Continue button; after Continue it does not come back. With every permission granted it
   never shows.
2. Sidebar: meetings sit under Today, Yesterday and dated headings, each row showing its
   title and "time · duration" ("in progress" while recording). "New recording" starts a
   meeting and opens it, and is disabled while one is recording.
3. Settings: the Settings entry at the bottom of the sidebar opens General, Permissions, Audio
   and AI as tabs; picking a meeting leaves Settings. The two selects there are the same component as
   the rest of the app.

## Check the popover by hand

Compare with the popover on the site (`http://localhost:1420/gallery.html` shows it with
sample data).

1. Idle: the header reads "Followgrid", a card says what is recorded (my voice, system audio),
   and a full-width Start capture button ends the window. Nothing scrolls.
2. Start a capture from the popover: a pulsing REC pill, the meeting title and a timer that
   counts seconds. Start one from the main window instead: the popover shows that meeting's
   title too.
3. Play audio and talk: my voice draws violet bars above the line, system audio orange bars
   below, newest on the right.
4. Pause: the pill reads "Paused" without pulsing, the timer stops and the waveform is flat.
   Resume: the timer goes on from where it stopped.
5. Pause, click outside the popover so it hides, then reload it (right click > Reload in a dev
   build) and open it from the tray: it still shows the meeting, "Paused" and the timer, and
   Resume and Stop work. The sidebar of the main window shows the same state with Pause or
   Resume and Stop buttons.

## Check the language by hand

1. With the system language set to French (System Settings > General > Language & Region on
   macOS), start the app: the popover and the main window are in French, dates read
   "Aujourd'hui" or "mar. 1 déc.", and a meeting started from the app is named
   "Réunion du ...". Any other system language gives English.
2. Settings > General > Language: pick English while the popover is open. Both windows switch
   at once without a restart; the choice survives a restart. Pick System to follow the
   computer again.
3. Error texts that come from the recording engine stay in English.

## Check pause and resume by hand

1. Start a capture from the popover. The round pause button is shown; Cmd/Ctrl+Shift+P with the
   popover focused does the same, and holding the keys toggles once.
2. Pause: the pill reads "Paused", the button turns into "Resume capture" (a play icon) and the waveform goes
   flat. Wait 20 s, resume, then speak for a few seconds.
3. Stop and open the meeting. The audio has no 20 s hole: the paused time is not part of the
   timeline.
4. With no recording the pause button is not shown and the shortcut does nothing.

## Check the meeting view by hand

1. Open a finished meeting. Under the title a line reads "Today, 08:02 · 12 min"; the "…" menu
   holds Copy as Markdown, Export to folder and Delete; there is no Reload button.
2. Notes and Transcription are tabs. Summary and Moments are cards, and a time chip in either
   starts the audio at that moment.
3. The player bar stays at the bottom while the pane scrolls: Play/Pause, a slider that moves
   the position without starting playback, and "elapsed / total".
4. A meeting without a summary or transcript says why (still processing, did not finish, or no
   model set up) and offers Open Settings. Stop a recording and leave its view open: the
   summary and transcript appear without any button once processing ends.

## Check audio capture by hand (Windows)

Windows 10 or 11 records the microphone as `me` and the system output as `others`. No
backend is involved beyond WASAPI, and system audio (loopback) needs no permission.

1. Start the app (`pnpm --filter desktop tauri dev`) and start a meeting from the popover.
2. Play some audio and talk. Both halves of the popover waveform should move. A stretch
   where nothing plays on the output is normal: loopback delivers no audio then.
3. If the microphone is turned off under Settings > Privacy > Microphone > "Let desktop
   apps access your microphone", starting the meeting fails with the permission error.
   A missing default input or output device fails the start with a "no audio device" error.
4. Device changes: with a meeting running, change the default output and input devices
   (Settings > System > Sound), then unplug and replug a headset that is the default
   device. Expect the same notices as on macOS: none for a switch, a "lost" notice when the
   device disappears with nothing to fall back to, a "recording again" notice when one
   returns. This path has been compiled for Windows but not run on a Windows machine.
5. Saved audio: same check as step 5 on macOS, with the data in `%LOCALAPPDATA%\Followgrid`.
6. Permission panel: open Settings > Permissions in the main window. The microphone row follows Settings > Privacy > Microphone (the global switch
   only) and the system audio row reads Granted. Click "Start test" while audio plays and you
   talk: both meters move. Turn the global microphone switch off, return to the app: the row
   reads Denied and "Open settings" opens that pane. This path has been written for Windows
   but not run on a Windows machine.

The hardware tests are ignored by default; run them on Windows with audio playing:

```sh
cargo test -p followgrid-audio -- --ignored
```

## Check one app's recording by hand

macOS 14.2 or later taps the chosen app and its helper processes (same bundle id prefix).
Windows 10 2004 or later records the process tree of the chosen executable. Neither path
has been run against a real call app yet.

1. Play sound in two apps, for example a browser video and a music player. Open Settings >
   Audio in the main window: "Record" lists "Whole system" and both apps, by name and id
   ("Refresh the list" picks up an app that started playing later).
2. Choose the browser, record a meeting for about 30 s and stop it. Play the audio back: the
   browser is heard as `others`, the music player is not. The microphone is still recorded
   as `me`.
3. Quit the browser and start a meeting: it does not start and the notice reads "the app
   chosen for recording is not running; start it, or record the whole system in Settings".
   The list keeps the browser as "(not running)", and no meeting row is added.
4. Choose "Whole system": the next recording captures every app again, as before.
5. Changing the choice while a meeting records has no effect on that meeting.

## Check the BYOK providers by hand

You need a key for one of the listed providers, for example Scaleway.

1. Open Settings > AI. "On this device" shows only the local models: no key, URL or Save
   control. Choose "Cloud provider" and pick Scaleway under "Provider": it saves at once, the
   URL field is absent, the model is a select that already lists the built-in models, and
   the badge says the provider is in the EU. Mistral shows the training reminder; OpenAI,
   Google Gemini and Claude show the US badge, Gemini the free-tier data warning and Claude
   the compatibility-layer note. The speech and search models stay listed under "On this
   device".
2. Pick another model: it persists after closing and reopening Settings. Store the key: once
   it is stored, the provider's own model list is added to the select with no button.
   Models from Google appear without a `models/` prefix. Replace and Remove key work, and a
   wrong key shows its error under the key field only.
3. Pick "Other (enter the URL)": the key form stays disabled until the URL and model are
   filled in and the field loses focus, so a key is never stored for an unsaved provider. An
   invalid URL shows its error under the URL field only. Every Custom URL shares one key.
   Switch back to a provider saved earlier: it still reports its own key.
4. Turn on Local Strict and reopen the panel: the list note says the provider's list could
   not be loaded and the built-in models stay. Nothing is sent.
5. A wrong key gives the "unauthorized" note, never the key itself.
6. With your own AI Studio key (and optionally an Anthropic key), run a summary on a short
   meeting and note whether the live model list loaded: the documents do not say whether
   Anthropic's compatibility layer answers `GET /models`.

## Design system

The app is styled with Tailwind CSS v4. `src/styles.css` is the only theme file: the design tokens
(`@theme`), the materials of each platform, the ui-sdk mapping and the defaults of bare elements.
Tailwind's own colours, sizes, radii and shadows are switched off, so `bg-red-500` or `text-sm` builds nothing.

- **Shared components** are in `src/components/` and carry their own classes. Screens import `Button`,
  `Input`, `Select`, `Switch`, `Tabs`, `Menu` and `ConfirmDialog` from there, not from ui-sdk.
- **Names** come from the theme: `bg-surface-sunken`, `text-text-secondary`, `rounded-panel`, `shadow-menu`.
  `p-4` is 16px.
- **Text** takes one role class, which sets the size, line height, weight and letter spacing:

| Class | Size / line, weight | Used for |
| :--- | :--- | :--- |
| `text-title` | 44/48, 300 | the page title |
| `text-section` | 30/33, 300 | dialog titles |
| `text-heading` | 24/28, 300 | sections, state cards, the live timer |
| `text-lead` | 17/27, 400 | the overview that opens a summary |
| `text-base` | 15/24, 400 | decisions, notes, transcript, fields, empty states |
| `text-label` | 14/20, 500 | buttons, row titles, settings, cards, navigation |
| `text-item` | 14/20, 400 | menu and list items, tabs, the text of a message |
| `text-meta` | 13/20, 400 | date and source line, help, snippets |
| `text-control` | 13/20, 500 | small buttons, sub-headings, "Details", speaker names |
| `text-caption` | 12/16, 500 | days, badges, counts |
| `font-geist-mono text-time` | 12/16, 400 | timestamps and the player |
| `text-key` | 11/16, 500 | shortcut keys |

The screens still have stylesheets of their own (`sidebar.css`, `summary.css`...). Each goes away when its
screen moves to utility classes. Being outside any layer, their rules win over the classes until then.
Tailwind v4 needs Safari 16.4 or Chrome 111.

The app is light only for now: the design has no dark values, so a dark system keeps the light look.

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
