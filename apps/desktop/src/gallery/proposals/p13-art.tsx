import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";

/** Every drawing shares one canvas, so the family keeps one scale and one stroke. */
const Art = (props: { children: JSX.Element }) => (
  <svg class="ev-art" viewBox="0 0 240 144" width="240" height="144" aria-hidden="true">
    {props.children}
  </svg>
);

const Sheet = (props: { x: number }) => <rect class="ev-sheet" x={props.x} y="12" width="96" height="120" rx="10" />;

/** The two sources: your microphone above, the call below, both running into one sheet. */
const Lanes = (props: { apart?: boolean; children?: JSX.Element }) => (
  <>
    <path class="ev-soft" d="M16 56H104M16 88H104" />
    <Show when={!props.apart}>
      <path d="M104 56c14 0 10 16 24 16M104 88c14 0 10-16 24-16" />
    </Show>
    {props.children}
  </>
);

/** The same two sources before anything is recorded: a start mark on each. */
const Starts = () => (
  <>
    <circle class="ev-me ev-sheet" cx="16" cy="56" r="3" />
    <circle class="ev-call" cx="16" cy="88" r="3" />
  </>
);

export const ART = {
  /* A recorded call, written down: the line in blue is yours. */
  home: () => (
    <Art>
      <Lanes>
        <rect class="ev-me-fill" x="24" y="53" width="28" height="6" rx="3" />
        <rect class="ev-me-fill" x="74" y="53" width="16" height="6" rx="3" />
        <rect class="ev-call-fill" x="56" y="85" width="14" height="6" rx="3" />
        <rect class="ev-call-fill" x="80" y="85" width="24" height="6" rx="3" />
      </Lanes>
      <Sheet x={128} />
      <path class="ev-ink" d="M144 34h40" />
      <path class="ev-soft" d="M144 52h64M144 64h52M144 76h60M144 116h48" />
      <path class="ev-me" d="M138 90v12M146 90h56M146 102h36" />
    </Art>
  ),
  first: () => (
    <Art>
      <Lanes>
        <Starts />
      </Lanes>
      <Sheet x={128} />
      <path class="ev-soft ev-dash" d="M144 34h40M144 56h64M144 72h52M144 88h60M144 104h36" />
    </Art>
  ),
  /* The notes are there; nothing under the lens matches. */
  search: () => (
    <Art>
      <Sheet x={64} />
      <path class="ev-ink" d="M80 34h40" />
      <path class="ev-soft" d="M80 52h64M80 64h52M80 76h60M80 88h44M80 104h56M80 116h32" />
      <circle class="ev-sheet" cx="152" cy="84" r="24" />
      <path d="M169 101l17 17" />
    </Art>
  ),
  /* Both tracks were recorded and hold no words: flat lanes, and nothing reaches the page. */
  speech: () => (
    <Art>
      <Lanes apart>
        <Starts />
      </Lanes>
      <Sheet x={128} />
      <path class="ev-ink" d="M144 34h40" />
    </Art>
  ),
  /* The page has its lines; the summary that should head it is only dashed. */
  summary: () => (
    <Art>
      <Sheet x={72} />
      <path class="ev-ink" d="M88 34h40" />
      <path class="ev-soft ev-dash" d="M88 52h64M88 64h52M88 76h60" />
      <path class="ev-soft" d="M88 98h64M88 110h52M88 122h36" />
    </Art>
  ),
  /* Rows an assistant could fill: nothing to tick. */
  actions: () => (
    <Art>
      <Sheet x={72} />
      <path class="ev-ink" d="M88 34h40" />
      <path class="ev-soft" d="M93 55a5 5 0 1 0 .01 0M93 81a5 5 0 1 0 .01 0M93 107a5 5 0 1 0 .01 0" />
      <path class="ev-soft ev-dash" d="M108 60h44M108 86h32M108 112h38" />
    </Art>
  ),
  /* Direction 2: the app's own objects, a transcript line, its time and a marked decision. */
  objects: () => (
    <Art>
      <rect class="ev-sheet" x="24" y="8" width="168" height="44" rx="10" />
      <circle class="ev-me-block" cx="40" cy="24" r="4" />
      <rect class="ev-chip" x="52" y="16" width="44" height="16" rx="4" />
      <text x="74" y="28">04:12</text>
      <path class="ev-soft" d="M38 40h132" />
      <rect class="ev-sheet" x="56" y="60" width="168" height="44" rx="10" />
      <circle class="ev-call" cx="72" cy="76" r="4" />
      <rect class="ev-chip" x="84" y="68" width="44" height="16" rx="4" />
      <text x="106" y="80">04:35</text>
      <path class="ev-soft" d="M70 92h112" />
      <path class="ev-me" d="M36 52v66q0 8 8 8h12" />
      <rect class="ev-me-block" x="56" y="114" width="76" height="24" rx="10" />
      <text class="ev-word" x="94" y="130">Décision</text>
    </Art>
  ),
  /* Direction 3: the six heights of the logo's bars, laid down as six lines of a page. */
  bars: () => (
    <Art>
      <path class="ev-soft" d="M28 66v12M44 45v54M60 27v90M76 54v36M92 40v64M108 66v12" />
      <path class="ev-ink" d="M136 42h15M136 54h54M136 78h31M136 90h58M136 102h13" />
      <path class="ev-me" d="M136 66h88" />
    </Art>
  ),
};

export type ArtName = keyof typeof ART;
