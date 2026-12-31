/** The scrolling pane beside the sidebar. A sticky child stops inside its padding: the player rests 16 above the
    window's edge. A page with a fixed header spans the pane, and what the keyboard reaches stops below that header. */
export const PANE =
  "@container/detail flex min-w-0 flex-col gap-6 overflow-y-auto bg-surface-canvas px-10 pt-16 pb-4 max-[1024px]:px-7 " +
  "has-[>.page]:scroll-pt-40 has-[>.page]:px-0! has-[>.page]:pt-0 has-[>.page]:pb-8";

/** The sidebar and the pane. With the sidebar hidden, a recorded call keeps the header on a line of its own. */
export const LAYOUT =
  "layout grid h-screen grid-cols-[288px_minmax(0,1fr)] bg-surface-canvas data-collapsed:grid-cols-[minmax(0,1fr)] " +
  "data-collapsed:data-live:grid-rows-[auto_minmax(0,1fr)]";

/** Drags the window through the overlay title bar (macOS only; no height elsewhere). */
export const TITLEBAR_DRAG = "absolute inset-x-0 top-0 h-(--titlebar-inset)";
