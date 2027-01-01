/** The app runs on macOS; `platform.ts` writes the system's name before the first render. */
export const onMac = () => document.documentElement.dataset.os === "macos";

/** ⌘ on macOS, Ctrl elsewhere. */
export const modifierKey = () => (onMac() ? "⌘" : "Ctrl+");
