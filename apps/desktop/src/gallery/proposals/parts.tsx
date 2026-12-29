import type { JSX } from "@solidjs/web";
import { createSignal, onSettled, Show } from "solid-js";
import { Icon } from "../../components/Icon";

/**
 * "Avant" beside "Après", stacked when the page is narrow or with `stack`. "Avant" is a picture of
 * the old state, so it is inert.
 */
export function Pair(props: { label?: string; stack?: boolean; before: JSX.Element; after: JSX.Element }) {
  return (
    <div class="prop-case">
      <Show when={props.label}>{(label) => <h4>{label()}</h4>}</Show>
      <div class="prop-pair" data-stack={props.stack ? "" : undefined}>
        <div class="prop-side">
          <span class="prop-tag">Avant</span>
          <div inert>{props.before}</div>
        </div>
        <div class="prop-side">
          <span class="prop-tag" data-after="">
            Après
          </span>
          <div class="prop-after">{props.after}</div>
        </div>
      </div>
    </div>
  );
}

/** The logo and name, with the markup of components/Sidebar.tsx. */
export const Brand = () => (
  <p class="brand">
    <span class="brand-mark" aria-hidden="true">
      <Icon name="audio-lines" size={15} />
    </span>
    Followgrid
  </p>
);

/** Draws a fixed-width window, scaled down when the page is narrower. */
export function Fit(props: { width: number; children: JSX.Element }) {
  let box!: HTMLDivElement;
  const [zoom, setZoom] = createSignal(1);
  onSettled(() => {
    const observer = new ResizeObserver(([entry]) => setZoom(Math.min(1, entry!.contentRect.width / props.width)));
    observer.observe(box);
    return () => observer.disconnect();
  });
  return (
    <div ref={(element) => (box = element)}>
      <div style={{ width: `${props.width}px`, zoom: zoom() }}>{props.children}</div>
    </div>
  );
}
