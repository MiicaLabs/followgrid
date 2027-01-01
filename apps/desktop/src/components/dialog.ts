/** Every dialog: one opaque surface, told apart from the veil by its shadow, which draws its edge. It makes room
    for a message, so its buttons stay clear of it, and a name with no space still wraps. */
export const DIALOG =
  "bottom-[min(var(--messages-height,0px),240px)] rounded-card-lg border-0 bg-surface-canvas wrap-break-word shadow-modal";

export const DIALOG_TITLE = "text-section";
