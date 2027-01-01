/** What the webview kept under a key; `blocked` when its storage cannot be read. */
export function stored(key: string, blocked: string | null = null): string | null {
  try {
    return localStorage.getItem(key);
  } catch {
    return blocked;
  }
}

/** Keeps a value for the next launch; `null` forgets it. With a blocked storage it only lasts for the session. */
export function store(key: string, value: string | null) {
  try {
    if (value === null) localStorage.removeItem(key);
    else localStorage.setItem(key, value);
  } catch {
    // The caller already applied the choice to what is on screen.
  }
}
