// MV3 service worker: single native messaging connection with request/response correlation.

const HOST_NAME = "sh.followgrid.nmh";
const REQUEST_TIMEOUT_MS = 10_000;
const BACKOFF_INITIAL_MS = 500;
const BACKOFF_MAX_MS = 30_000;

/**
 * @typedef {{ code: string, message: string }} ProtocolError
 * @typedef {{ id: string, type: string, payload?: unknown }} NativeRequest
 * @typedef {{ id: string, ok: true, payload?: unknown }
 *   | { id: string, ok: false, error: ProtocolError | string }} NativeResponse
 * @typedef {{ type: string, payload?: unknown }} BridgeRequest
 * @typedef {{ ok: true, payload?: unknown } | { ok: false, error: ProtocolError }} BridgeResponse
 * @typedef {{ resolve: (payload: unknown) => void, reject: (error: ProtocolError) => void,
 *   timer: ReturnType<typeof setTimeout> }} Pending
 */

/** @type {chrome.runtime.Port | null} */
let port = null;
let connected = false;
let attempt = 0;
/** @type {ReturnType<typeof setTimeout> | null} */
let reconnectTimer = null;
/** @type {Map<string, Pending>} */
const pending = new Map();

/** @param {string} code @param {string} message @returns {ProtocolError} */
const protocolError = (code, message) => ({ code, message });

/** @param {unknown} value @returns {ProtocolError} */
function normalizeError(value) {
  if (typeof value === "string") return protocolError("host_error", value);
  if (value && typeof value === "object") {
    const { code, message } = /** @type {Record<string, unknown>} */ (value);
    return protocolError(typeof code === "string" ? code : "host_error", typeof message === "string" ? message : "Unknown error");
  }
  return protocolError("host_error", "Unknown error");
}

/**
 * Sends one request to the native host and resolves with the response payload.
 * @param {string} type
 * @param {unknown} [payload]
 * @param {number} [timeoutMs]
 * @returns {Promise<unknown>}
 */
function request(type, payload, timeoutMs = REQUEST_TIMEOUT_MS) {
  return new Promise((resolve, reject) => {
    if (!port) {
      reject(protocolError("not_connected", "Native host is not connected"));
      return;
    }
    const id = crypto.randomUUID();
    const timer = setTimeout(() => {
      pending.delete(id);
      reject(protocolError("timeout", `No response to "${type}" within ${timeoutMs} ms`));
    }, timeoutMs);
    pending.set(id, { resolve, reject, timer });
    /** @type {NativeRequest} */
    const message = payload === undefined ? { id, type } : { id, type, payload };
    try {
      port.postMessage(message);
    } catch (error) {
      clearTimeout(timer);
      pending.delete(id);
      reject(protocolError("send_failed", error instanceof Error ? error.message : String(error)));
    }
  });
}

/** @param {ProtocolError} error */
function rejectAllPending(error) {
  for (const entry of pending.values()) {
    clearTimeout(entry.timer);
    entry.reject(error);
  }
  pending.clear();
}

/** @param {unknown} message */
function onNativeMessage(message) {
  if (!message || typeof message !== "object") return;
  const response = /** @type {Partial<NativeResponse>} */ (message);
  if (typeof response.id !== "string") return;
  const entry = pending.get(response.id);
  if (!entry) return; // Late reply after a timeout.
  pending.delete(response.id);
  clearTimeout(entry.timer);
  if (response.ok === true) entry.resolve(response.payload);
  else entry.reject(normalizeError("error" in response ? response.error : undefined));
}

function scheduleReconnect() {
  if (reconnectTimer !== null) return;
  const base = Math.min(BACKOFF_MAX_MS, BACKOFF_INITIAL_MS * 2 ** attempt);
  // Jitter keeps several browser profiles from retrying in lockstep.
  const delay = Math.round(base / 2 + Math.random() * (base / 2));
  attempt += 1;
  reconnectTimer = setTimeout(() => {
    reconnectTimer = null;
    connect();
  }, delay);
}

/** @param {chrome.runtime.Port} closed */
function onDisconnect(closed) {
  // Must be read in this callback, otherwise Chrome logs an unchecked runtime.lastError.
  const reason = chrome.runtime.lastError?.message ?? "Native host disconnected";
  if (port !== closed) return;
  port = null;
  connected = false;
  rejectAllPending(protocolError("disconnected", reason));
  scheduleReconnect();
}

function connect() {
  if (port) return;
  if (reconnectTimer !== null) {
    clearTimeout(reconnectTimer);
    reconnectTimer = null;
  }
  const opened = chrome.runtime.connectNative(HOST_NAME);
  port = opened;
  opened.onMessage.addListener(onNativeMessage);
  opened.onDisconnect.addListener(onDisconnect);

  const { version } = chrome.runtime.getManifest();
  request("ping", { extensionVersion: version }).then(
    () => {
      if (port !== opened) return;
      connected = true;
      attempt = 0;
    },
    () => {
      // A silent or failing host is treated like a dead one: drop the port and retry with backoff.
      if (port !== opened) return;
      opened.disconnect();
      onDisconnect(opened);
    },
  );
}

/**
 * @param {unknown} message
 * @returns {message is BridgeRequest}
 */
function isBridgeRequest(message) {
  return (
    !!message &&
    typeof message === "object" &&
    typeof (/** @type {Record<string, unknown>} */ (message).type) === "string"
  );
}

chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (sender.id !== chrome.runtime.id) return false;
  if (!isBridgeRequest(message)) {
    sendResponse({ ok: false, error: protocolError("bad_request", "Expected { type, payload? }") });
    return false;
  }
  if (message.type === "status") {
    sendResponse({ ok: true, payload: { connected } });
    return false;
  }
  request(message.type, message.payload).then(
    (payload) => sendResponse({ ok: true, payload }),
    (error) => sendResponse({ ok: false, error }),
  );
  return true; // Keeps the channel open for the async response.
});

chrome.runtime.onStartup.addListener(connect);
chrome.runtime.onInstalled.addListener(connect);
connect();
