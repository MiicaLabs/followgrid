import { onSettled } from "solid-js";
import type { Event } from "@followgrid/protocol-ts";
import { subscribe } from "./ipc";

/** Listens to daemon events for the lifetime of the calling component. */
export function useDaemonEvents(handler: (event: Event) => void): void {
  onSettled(() => {
    let stop: (() => void) | undefined;
    let disposed = false;
    void subscribe(handler).then((unlisten) => {
      if (disposed) unlisten();
      else stop = unlisten;
    });
    return () => {
      disposed = true;
      stop?.();
    };
  });
}
