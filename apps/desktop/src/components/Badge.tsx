import type { JSX } from "@solidjs/web";

/** A 24 high pill in ink. `human` marks what the user noted: a line, no fill. On a card, the fill is the canvas. */
export function Badge(props: { tone?: "human"; children: JSX.Element }) {
  return (
    <span
      class={`badge inline-flex h-6 items-center gap-1.5 rounded-pill px-2.5 text-caption whitespace-nowrap text-text-primary ${
        props.tone === "human"
          ? "bg-transparent inset-ring inset-ring-current"
          : "bg-surface-sunken in-[.card]:bg-surface-canvas"
      }`}
    >
      {props.children}
    </span>
  );
}

/** How many things wait. */
export function Count(props: { children: JSX.Element }) {
  return (
    <span class="inline-grid h-5.5 min-w-5.5 place-items-center rounded-pill bg-text-primary px-1.5 text-caption tabular-nums text-text-inverse">
      {props.children}
    </span>
  );
}

/** One key of a shortcut, the size of a small button. */
export function KeyCap(props: { children: JSX.Element }) {
  return (
    <kbd class="inline-grid h-7.5 min-w-7.5 place-items-center rounded-sm border border-b-2 border-border-hairline bg-surface-canvas px-2 font-inter text-label">
      {props.children}
    </kbd>
  );
}

/** The keys of a shortcut. */
export function Kbd(props: { children: JSX.Element }) {
  return (
    <kbd class="inline-flex h-5 items-center rounded-kbd border border-border-hairline bg-surface-canvas px-1.25 font-inter text-key text-text-secondary">
      {props.children}
    </kbd>
  );
}
