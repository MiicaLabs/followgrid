import type { AudioSourceDto, PermissionStatusDto } from "@followgrid/protocol-ts";

/** Peak above which a stream counts as carrying sound. */
const SOUND_PEAK = 0.01;

export const carriesSound = (peak: number) => peak > SOUND_PEAK;

/** True when `source` carries sound while the other stream is quiet: the two are not mixed. */
export function heardAlone(peaks: Record<AudioSourceDto, number>, source: AudioSourceDto): boolean {
  const other = source === "mic" ? "system" : "mic";
  return carriesSound(peaks[source]) && !carriesSound(peaks[other]);
}

export type CallState = "verified" | "silent" | "denied" | "granted" | "unchecked";

/** What is known about the call's sound. macOS does not say whether it is allowed: only the level test does. */
export function callState(
  status: PermissionStatusDto | undefined,
  heard: Record<AudioSourceDto, boolean>,
  running: boolean,
): CallState {
  if (heard.system) return "verified";
  if (status === "denied") return "denied";
  // Silence proves nothing until the test is over.
  if (heard.mic && !running) return "silent";
  return status === "granted" ? "granted" : "unchecked";
}
