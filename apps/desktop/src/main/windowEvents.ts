import { getCurrentWindow } from "@tauri-apps/api/window";
import { onSettled } from "solid-js";

/** Marks the page while the window is in full screen, which has no traffic lights and only changes with the window's size. */
export function followFullscreen() {
  onSettled(() => {
    let settle: ReturnType<typeof setTimeout> | undefined;
    const check = () =>
      void getCurrentWindow()
        .isFullscreen()
        .then((full) => document.documentElement.toggleAttribute("data-fullscreen", full));
    const follow = () => {
      check();
      // macOS can report the old state while it is still animating.
      clearTimeout(settle);
      settle = setTimeout(check, 1000);
    };
    follow();
    window.addEventListener("resize", follow);
    return () => {
      window.removeEventListener("resize", follow);
      clearTimeout(settle);
    };
  });
}

/** ⌘W closes the window, ⌘K searches, ⌘, opens the settings; with Ctrl elsewhere. */
export function listenShortcuts(on: { search: () => void; settings: () => void }) {
  onSettled(() => {
    const press = (event: KeyboardEvent) => {
      if (!event.metaKey && !event.ctrlKey) return;
      if (event.key === "w") void getCurrentWindow().close();
      if (event.key === "k") {
        event.preventDefault();
        on.search();
      }
      if (event.key === ",") {
        event.preventDefault();
        on.settings();
      }
    };
    window.addEventListener("keydown", press);
    return () => window.removeEventListener("keydown", press);
  });
}
