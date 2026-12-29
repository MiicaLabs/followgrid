import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";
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
