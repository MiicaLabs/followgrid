import { createEffect, createSignal, onSettled } from "solid-js";
import { nextSpeed, rate, rewound, setRate, spaceTogglesPlay } from "./playerView";

/** Where a play link or a search asks the player to begin, for one meeting. */
export interface PlayStart {
  id: string;
  ms: number;
  /** A passage found by a search waits there without a sound. */
  quiet?: boolean;
}

/** The playback of one meeting's audio, around the element that `MeetingAudio` puts on the page. */
export function createPlayer(props: { meetingId: string; start: PlayStart | null }) {
  const [playedMs, setPlayedMs] = createSignal(0);
  const [durationMs, setDurationMs] = createSignal(0);
  const [playing, setPlaying] = createSignal(false);
  const [playable, setPlayable] = createSignal(true);
  let audio: HTMLAudioElement | undefined;

  const seek = (ms: number) => {
    if (!audio) return;
    audio.currentTime = ms / 1000;
    void audio.play().catch(() => undefined);
  };

  const toggle = () => {
    if (!audio) return;
    if (audio.paused) void audio.play().catch(() => undefined);
    else audio.pause();
  };

  const seekQuietly = (ms: number) => {
    if (audio) audio.currentTime = ms / 1000;
  };

  // The speed is kept for the session: each new audio element takes it on load.
  createEffect(rate, (value) => {
    if (audio) audio.playbackRate = value;
  });

  // Space plays or pauses unless the focused element has a use for it.
  onSettled(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.code !== "Space" || event.repeat || event.defaultPrevented || event.metaKey || event.ctrlKey || event.altKey) return;
      const element = event.target instanceof HTMLElement ? event.target : document.body;
      if (!spaceTogglesPlay({ tag: element.tagName, editable: element.isContentEditable, role: element.getAttribute("role") })) return;
      event.preventDefault();
      toggle();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  // A link's start waits for the audio metadata: a position cannot be set before it is known.
  let waiting: PlayStart | null = null;
  const begin = ({ ms, quiet }: PlayStart) => (quiet ? seekQuietly(ms) : seek(ms));
  createEffect(
    () => props.start,
    (start) => {
      if (start === null || start.id !== props.meetingId) return;
      if (audio && audio.readyState >= HTMLMediaElement.HAVE_METADATA) begin(start);
      else waiting = start;
    },
  );
  const onMetadata = () => {
    if (audio) audio.playbackRate = rate();
    if (waiting === null) return;
    const asked = waiting;
    waiting = null;
    begin(asked);
  };

  return {
    playedMs,
    durationMs,
    playing,
    playable,
    rate,
    /** Plays from a moment. */
    seek,
    /** Moves to a moment, playing or not as before. */
    seekQuietly,
    toggle,
    back: () => seekQuietly(rewound(playedMs())),
    changeSpeed: () => setRate(nextSpeed(rate())),
    /** Tries the audio again after a failure. */
    retry: () => setPlayable(true),
    attach: (element: HTMLAudioElement) => (audio = element),
    onMetadata,
    setPlayedMs,
    setDurationMs,
    setPlaying,
    fail: () => setPlayable(false),
  };
}

export type Player = ReturnType<typeof createPlayer>;
