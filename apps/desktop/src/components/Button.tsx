import { Button as UiButton } from "@ui-sdk/solid/button";
import type { ComponentProps } from "@solidjs/web";
import { omit } from "solid-js";

const BASE =
  "inline-flex cursor-default items-center justify-center gap-2 rounded-pill border select-none " +
  "transition-[background-color,scale] delay-0 motion-safe:not-data-disabled:active:scale-98 data-disabled:opacity-(--opacity-disabled) " +
  "data-pending:before:box-border data-pending:before:size-4 data-pending:before:animate-spin data-pending:before:rounded-full " +
  "data-pending:before:border-2 data-pending:before:border-current/30 data-pending:before:border-t-current";

/** Each dark fill has a focus line of its own: the ink one would vanish on it. */
const VARIANTS = {
  outline: "border-border-strong bg-surface-canvas text-text-primary not-data-disabled:hover:bg-surface-sunken",
  solid:
    "border-text-primary bg-text-primary text-text-inverse not-data-disabled:hover:bg-primary-hover " +
    "focus-visible:outline-offset-0 focus-visible:outline-border-control",
  ghost: "border-transparent bg-transparent text-text-primary not-data-disabled:hover:bg-fill-hover",
  destructive:
    "border-danger bg-danger text-text-inverse not-data-disabled:hover:border-danger-hover " +
    "not-data-disabled:hover:bg-danger-hover focus-visible:-outline-offset-4 focus-visible:outline-text-inverse",
};

const SIZES = {
  sm: "h-8 px-3.5 text-control",
  md: "h-9.5 px-4.5 text-label",
  lg: "h-11.5 px-6 text-label",
};

interface Look {
  /** One solid button per area; `destructive` only confirms the deletion of a meeting. */
  variant?: keyof typeof VARIANTS;
  size?: keyof typeof SIZES;
}

/** The look of a button, for the ui-sdk parts that draw one themselves. */
export const buttonClass = (look: Look = {}) =>
  `${BASE} ${VARIANTS[look.variant ?? "outline"]} ${SIZES[look.size ?? "md"]}`;

/** A pill in three heights: 32, 38 and 46. */
export function Button(props: Omit<ComponentProps<typeof UiButton>, "class"> & Look & { class?: string }) {
  const rest = omit(props, "variant", "size", "class");
  return <UiButton {...rest} class={`${buttonClass(props)} ${props.class ?? ""}`} />;
}

/** A 36 px circle around an icon. It has no text, so it needs an `aria-label`. */
export const ICON_BUTTON =
  "icon-button inline-grid size-9 cursor-default place-items-center rounded-pill border-0 bg-transparent p-0 " +
  "text-text-primary hover:bg-fill-hover active:bg-fill-pressed disabled:bg-transparent disabled:opacity-(--opacity-disabled)";
