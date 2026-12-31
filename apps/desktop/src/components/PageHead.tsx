import type { JSX } from "@solidjs/web";
import { createScrolledPast } from "./scrolledPast";

/** The reading column of a page with a fixed header; the pane gives up its own padding (`PANE`). */
export const COLUMN = "mx-auto w-full max-w-204 px-10 max-[1024px]:px-6";

/** The header of a page, which stays while the rest scrolls and then takes a hairline. Its page has the `page` class.
    It covers the window's drag strip, so it drags the window itself. */
export function PageHead(props: { id: string; title: string; focusable?: boolean; children?: JSX.Element }) {
  let top!: HTMLDivElement;
  const scrolled = createScrolledPast(() => top);
  return (
    <>
      <div class="-mb-px h-px" ref={(element) => (top = element)} />
      {/* The padding clears the drag strip and the buttons shown while the sidebar is hidden. While a call is
          recorded too, those have a line of their own above. */}
      <div
        class="sticky top-0 z-3 border-b border-transparent bg-surface-canvas pt-14 pb-3 select-none data-scrolled:border-border-hairline [.layout[data-collapsed][data-live]_&]:pt-5"
        data-scrolled={scrolled() ? "" : undefined}
        data-tauri-drag-region
      >
        <div class={`${COLUMN} flex flex-col items-start gap-2`} data-tauri-drag-region>
          <h1 id={props.id} class="text-title" tabindex={props.focusable ? "-1" : undefined} data-tauri-drag-region>
            {props.title}
          </h1>
          {props.children}
        </div>
      </div>
    </>
  );
}
