import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";

const Sheet = (props: { x: number }) => <rect class="art-sheet" x={props.x} y="12" width="96" height="120" rx="10" />;

/** The two sources, your microphone above and the call below, before anything is said. */
const Starts = () => (
  <>
    <path class="art-soft" d="M16 56H104M16 88H104" />
    <circle class="art-me art-sheet" cx="16" cy="56" r="3" />
    <circle class="art-call" cx="16" cy="88" r="3" />
  </>
);

const Join = () => <path d="M104 56c14 0 10 16 24 16M104 88c14 0 10-16 24-16" />;

const ART = {
  /* A recorded call, written down: the lines in blue are yours. */
  home: () => (
    <>
      <path class="art-soft" d="M16 56H104M16 88H104" />
      <Join />
      <path class="art-me art-voice" d="M27 56h22M77 56h10" />
      <path class="art-voice" d="M59 88h8M83 88h18" />
      <Sheet x={128} />
      <path class="art-ink" d="M144 34h40" />
      <path class="art-soft" d="M144 52h64M144 64h52M144 76h60M144 116h48" />
      <path class="art-me" d="M138 90v12M146 90h56M146 102h36" />
    </>
  ),
  first: () => (
    <>
      <Join />
      <Starts />
      <Sheet x={128} />
      <path class="art-soft art-dash" d="M144 34h40M144 56h64M144 72h52M144 88h60M144 104h36" />
    </>
  ),
  /* A word is typed; the rows under it stay empty. */
  search: () => (
    <>
      <rect class="art-sheet" x="40" y="16" width="160" height="32" rx="16" />
      <path class="art-ink" d="M58 32h48" />
      <path class="art-me" d="M114 25v14" />
      <path class="art-soft art-dash" d="M58 70h72M58 82h44M58 106h88M58 118h36" />
    </>
  ),
  /* Both tracks were recorded and hold no words: nothing reaches the page. */
  speech: () => (
    <>
      <Starts />
      <Sheet x={128} />
      <path class="art-ink" d="M144 34h40" />
    </>
  ),
  actions: () => (
    <>
      <Sheet x={72} />
      <path class="art-ink" d="M88 34h40" />
      <path class="art-soft art-dash" d="M88 60h64M88 72h40M88 98h56M88 110h32" />
    </>
  ),
};

export const EmptyArt = (props: { name: keyof typeof ART }) => (
  <svg class="empty-art" viewBox="0 0 240 144" width="240" height="144" aria-hidden="true">
    {ART[props.name]()}
  </svg>
);

/** A whole page or tab with nothing in it yet: a drawing, what it means, and the next step when there is one. */
export function EmptyPage(props: { art: keyof typeof ART; title?: string; text: string; children?: JSX.Element }) {
  return (
    <div class="empty-page">
      <EmptyArt name={props.art} />
      <Show when={props.title}>{(title) => <h2>{title()}</h2>}</Show>
      <p>{props.text}</p>
      {props.children}
    </div>
  );
}
