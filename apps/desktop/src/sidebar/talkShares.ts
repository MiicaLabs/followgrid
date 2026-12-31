import { createSignal } from "solid-js";
import { listSegments } from "../ipc";
import { talkShare } from "../rules/talkShare";

/** How much of each meeting the user spoke, 0 to 100, read once per meeting when its row comes into view. */
export function createTalkShares() {
  const [shares, setShares] = createSignal(new Map<string, number>());
  const asked = new Set<string>();

  const read = async (id: string) => {
    if (asked.has(id)) return;
    asked.add(id);
    try {
      const { mic, system } = talkShare(await listSegments(id));
      if (mic + system > 0) setShares((current) => new Map(current).set(id, mic));
    } catch {
      // The row keeps a neutral orb, and asks again the next time it is drawn.
      asked.delete(id);
    }
  };

  return { shares, read };
}
