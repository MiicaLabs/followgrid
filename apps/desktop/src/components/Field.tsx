import { Input as UiInput } from "@ui-sdk/solid/input";
import { styled } from "./styled";

/** The edge every field shares. An invalid one thickens in ink; its message says what is wrong. */
export const FIELD =
  "rounded-control border border-border-control bg-surface-canvas text-text-primary " +
  "data-disabled:border-border-hairline data-disabled:bg-surface-sunken data-disabled:text-text-disabled " +
  "data-invalid:border-[1.5px] data-invalid:border-text-primary aria-invalid:border-[1.5px] aria-invalid:border-text-primary";

/** A text field, 38 high. */
export const Input = styled(
  UiInput,
  `${FIELD} h-9.5 px-3.5 text-base placeholder:text-text-muted ` +
    "disabled:border-border-hairline disabled:bg-surface-sunken disabled:text-text-disabled",
);

/** The error under a field: an icon and a sentence, in ink. */
export const FIELD_ERROR = "field-error flex items-start gap-1.5 text-control text-text-primary";
