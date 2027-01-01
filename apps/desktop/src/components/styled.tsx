import type { JSX } from "@solidjs/web";

/** A ui-sdk part with our classes. The caller's own classes come after them. */
export function styled<P extends { class?: unknown }>(Part: (props: P) => JSX.Element, classes: string) {
  return (props: Omit<P, "class"> & { class?: string }) => (
    <Part {...(props as unknown as P)} class={`${classes} ${props.class ?? ""}`} />
  );
}
