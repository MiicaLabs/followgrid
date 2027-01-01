import {
  NumberInput,
  NumberInputControl,
  NumberInputDecrement,
  NumberInputGroup,
  NumberInputIncrement,
} from "@ui-sdk/solid/number-input";
import { t } from "../i18n";
import { FIELD } from "./Field";

const STEP =
  "size-9.5 cursor-default rounded-none border-0 bg-transparent text-text-primary hover:bg-surface-sunken " +
  "first:rounded-l-control last:rounded-r-control";

/** A whole number between its two step buttons, then its unit. A value out of range is brought back in it. */
export function NumberField(props: {
  value: number | null;
  min: number;
  max: number;
  unit: string;
  labelledBy: string;
  describedBy?: string;
  placeholder?: string;
  onChange: (value: number | null) => void;
  /** The field is left or a button released: the time to save. */
  onCommit: (value: number | null) => void;
}) {
  return (
    <NumberInput
      class="flex-row items-center gap-3"
      value={props.value}
      min={props.min}
      max={props.max}
      onValueChange={props.onChange}
      onValueCommit={props.onCommit}
    >
      <NumberInputGroup class={`${FIELD} items-center has-[input:focus-visible]:outline-2 has-[input:focus-visible]:-outline-offset-2 has-[input:focus-visible]:outline-text-primary`}>
        <NumberInputDecrement class={STEP} aria-label={t().retention.less} />
        <NumberInputControl
          class="h-9.5 w-20 outline-none! rounded-none border-0 bg-transparent px-1 text-center text-label placeholder:text-text-muted"
          placeholder={props.placeholder}
          aria-labelledby={props.labelledBy}
          aria-describedby={props.describedBy}
        />
        <NumberInputIncrement class={STEP} aria-label={t().retention.more} />
      </NumberInputGroup>
      <span class="min-w-9">{props.unit}</span>
    </NumberInput>
  );
}
