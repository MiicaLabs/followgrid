# Followgrid Companion (Chrome extension)

Manifest V3 extension that talks to the local Followgrid app through the
native messaging host `sh.followgrid.nmh` (the `followgrid-nmh` binary). It
requests only the `nativeMessaging` permission, has no host permissions and
loads no remote code. There is no bundler: `background.js` is loaded as is.

## Load unpacked

1. Open `chrome://extensions` and enable Developer mode.
2. Choose "Load unpacked" and select this directory (`apps/chrome-ext`).
3. Copy the extension ID shown on the card; the host manifest needs it.

## Native host manifest

Chrome finds the host through a JSON manifest named `sh.followgrid.nmh.json`:

```json
{
  "name": "sh.followgrid.nmh",
  "description": "Followgrid native messaging host",
  "path": "/absolute/path/to/followgrid-nmh",
  "type": "stdio",
  "allowed_origins": ["chrome-extension://<EXTENSION_ID>/"]
}
```

Install location (current user), macOS:
`~/Library/Application Support/Google/Chrome/NativeMessagingHosts/`. On Linux:
`~/.config/google-chrome/NativeMessagingHosts/`. On Windows, a registry key
under `HKCU\Software\Google\Chrome\NativeMessagingHosts\sh.followgrid.nmh`
points to the manifest file. `path` must be absolute.

## Wire framing

Each message in both directions is UTF-8 JSON preceded by its byte length as
an unsigned 32-bit little-endian integer (the framing used by `followgrid-nmh`
and required by Chrome). Chrome caps host-to-browser messages at 1 MiB and
browser-to-host messages at 64 MiB.

## Message protocol

Requests, extension to host:

```json
{ "id": "<uuid>", "type": "ping", "payload": { "extensionVersion": "0.1.0" } }
```

Responses, host to extension. `id` echoes the request; exactly one of `payload`
(success) or `error` (failure) is present:

```json
{ "id": "<uuid>", "ok": true, "payload": {} }
{ "id": "<uuid>", "ok": false, "error": { "code": "unsupported", "message": "..." } }
```

Behaviour of the service worker (`background.js`):

- Connects at startup with `chrome.runtime.connectNative("sh.followgrid.nmh")`
  and sends a `ping` handshake. The connection counts as ready once the ping
  succeeds.
- Each request gets a fresh `id` and a 10 s timeout. Failures are reported as
  `{ code, message }` with local codes `not_connected`, `timeout`,
  `disconnected`, `send_failed` and `bad_request`. A host string error is
  wrapped as `host_error`.
- On disconnect (reason read from `chrome.runtime.lastError`) all pending
  requests fail with `disconnected` and a reconnect is scheduled with
  exponential backoff (0.5 s doubling to 30 s, with jitter).

Bridge for the extension's own pages (popup, options): send
`chrome.runtime.sendMessage({ type, payload })` and receive
`{ ok: true, payload }` or `{ ok: false, error }`. The type `status` is
answered locally with `{ connected: boolean }`; every other type is forwarded
to the host. Messages from other extensions are ignored.

## Type check

```sh
pnpm --filter @followgrid/chrome-ext typecheck
```
