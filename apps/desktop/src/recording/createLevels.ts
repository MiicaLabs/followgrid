import { createSignal } from "solid-js";
import type { AudioSourceDto } from "@followgrid/protocol-ts";
import { useDaemonEvents } from "../events";
import { carriesSound, toPercent } from "../rules/soundLevel";

const SILENCE: Record<AudioSourceDto, number> = { mic: 0, system: 0 };
const UNHEARD: Record<AudioSourceDto, boolean> = { mic: false, system: false };

/** The level of each source of the call (0 to 100), and whether sound came from it. */
export function createLevels() {
  const [levels, setLevels] = createSignal(SILENCE);
  const [heard, setHeard] = createSignal(UNHEARD);
  useDaemonEvents((event) => {
    if (event.type === "audio_level") {
      setLevels((current) => ({ ...current, [event.source]: toPercent(event.peak) }));
      if (carriesSound(event.peak)) {
        setHeard((current) => (current[event.source] ? current : { ...current, [event.source]: true }));
      }
    }
    // No level follows a pause or a lost source: the last one would stay lit. The source still there comes back at once.
    if (event.type === "meeting_paused" || (event.type === "warning" && event.code === "capture_source_lost")) {
      setLevels(SILENCE);
      setHeard(UNHEARD);
    }
  });
  return { levels, heard };
}
