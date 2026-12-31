import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";

const SOFT = "stroke-border-emphasis";
const INK = "stroke-text-muted";
const ME = "stroke-audio-me";
const SHEET = "fill-surface-canvas";
const CALL = "fill-surface-sunken stroke-text-muted";
const VOICE = "stroke-6";
const DASH = "[stroke-dasharray:4_5]";

const Sheet = (props: { x: number }) => <rect class={SHEET} x={props.x} y="12" width="96" height="120" rx="10" />;

/** The two sources, your microphone above and the call below, before anything is said. */
const Starts = () => (
  <>
    <path class={SOFT} d="M16 56H104M16 88H104" />
    <circle class={`${ME} ${SHEET}`} cx="16" cy="56" r="3" />
    <circle class={CALL} cx="16" cy="88" r="3" />
  </>
);

const Join = () => <path d="M104 56c14 0 10 16 24 16M104 88c14 0 10-16 24-16" />;

const ART = {
  /* A recorded call, written down: the lines in blue are yours. */
  home: () => (
    <>
      <path class={SOFT} d="M16 56H104M16 88H104" />
      <Join />
      <path class={`${ME} ${VOICE}`} d="M27 56h22M77 56h10" />
      <path class={VOICE} d="M59 88h8M83 88h18" />
      <Sheet x={128} />
      <path class={INK} d="M144 34h40" />
      <path class={SOFT} d="M144 52h64M144 64h52M144 76h60M144 116h48" />
      <path class={ME} d="M138 90v12M146 90h56M146 102h36" />
    </>
  ),
  first: () => (
    <>
      <Join />
      <Starts />
      <Sheet x={128} />
      <path class={`${SOFT} ${DASH}`} d="M144 34h40M144 56h64M144 72h52M144 88h60M144 104h36" />
    </>
  ),
  /* A word is typed; the rows under it stay empty. */
  search: () => (
    <>
      <rect class={SHEET} x="40" y="16" width="160" height="32" rx="16" />
      <path class={INK} d="M58 32h48" />
      <path class={ME} d="M114 25v14" />
      <path class={`${SOFT} ${DASH}`} d="M58 70h72M58 82h44M58 106h88M58 118h36" />
    </>
  ),
  /* Both tracks were recorded and hold no words: nothing reaches the page. */
  speech: () => (
    <>
      <Starts />
      <Sheet x={128} />
      <path class={INK} d="M144 34h40" />
    </>
  ),
  actions: () => (
    <>
      <Sheet x={72} />
      <path class={INK} d="M88 34h40" />
      <path class={`${SOFT} ${DASH}`} d="M88 60h64M88 72h40M88 98h56M88 110h32" />
    </>
  ),
};

export const EmptyArt = (props: { name: keyof typeof ART }) => (
  // Orange is left to recording.
  <svg
    class="max-w-full flex-none fill-none stroke-step-dot stroke-[1.5]"
    stroke-linecap="round"
    stroke-linejoin="round"
    viewBox="0 0 240 144"
    width="240"
    height="144"
    aria-hidden="true"
  >
    {ART[props.name]()}
  </svg>
);

/** One centred column: a drawing, a sentence, a button. Inside a meeting it hangs from the tab, not from the
    middle of the pane. */
export const EMPTY_PAGE =
  "m-auto flex max-w-[420px] flex-col items-center gap-3 text-center text-balance text-text-secondary in-[.meeting-detail]:pt-10";

/** A whole page or tab with nothing in it yet: a drawing, what it means, and the next step when there is one. */
export function EmptyPage(props: { art: keyof typeof ART; title?: string; text: string; children?: JSX.Element }) {
  return (
    <div class={EMPTY_PAGE}>
      <EmptyArt name={props.art} />
      <Show when={props.title}>{(title) => <h2 class="text-heading text-text-primary">{title()}</h2>}</Show>
      <p>{props.text}</p>
      {props.children}
    </div>
  );
}
