import { Select as UiSelect, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { For, Show } from "solid-js";
import { FIELD } from "./Field";
import { POPUP, POPUP_ITEM } from "./popup";

const TRIGGER = `${FIELD} h-10 cursor-default pr-3 pl-3.5 text-label select-none not-data-disabled:hover:bg-surface-sunken`;

/** The tick is two borders, turned. */
const ITEM =
  `${POPUP_ITEM} relative pr-10 data-selected:after:absolute data-selected:after:top-1/2 data-selected:after:right-4 ` +
  "data-selected:after:h-2.25 data-selected:after:w-1 data-selected:after:-translate-y-[65%] data-selected:after:rotate-45 " +
  "data-selected:after:border-r-2 data-selected:after:border-b-2";

/** A line above the first item of a group. */
const GROUP_START =
  "mt-1.5 before:absolute before:inset-x-2 before:-top-[5px] before:border-t before:border-border-hairline";

/** A list of choices, 40 high. The chosen one is ticked, and a choice may end with a small note. */
export function Select(props: {
  value: string;
  /** `note` ends the line in the menu; `first` starts a group. */
  items: { value: string; label: string; note?: string; first?: boolean; disabled?: boolean }[];
  onChange: (value: string) => void;
  labelledBy?: string;
  label?: string;
  describedBy?: string;
  invalid?: boolean;
  disabled?: boolean;
  placeholder?: string;
  /** Runs as the list opens, to read its choices again. */
  onOpen?: () => void;
  /** A line under the choices. */
  footer?: string;
}) {
  return (
    <UiSelect
      // No choice yet is null to the select, which then shows the placeholder.
      value={props.value || null}
      items={props.items}
      disabled={props.disabled}
      aria-invalid={props.invalid ? "true" : undefined}
      aria-describedby={props.describedBy}
      onOpenChange={(open) => open && props.onOpen?.()}
      onValueChange={(value) => value !== null && props.onChange(value as string)}
    >
      <SelectTrigger
        class={TRIGGER}
        aria-label={props.label}
        aria-labelledby={props.labelledBy}
        aria-describedby={props.describedBy}
      >
        <SelectValue class="min-w-0 truncate" placeholder={props.placeholder} />
      </SelectTrigger>
      <SelectContent class={POPUP}>
        <For each={props.items}>
          {(item) => (
            <SelectItem class={`${ITEM} ${item.first ? GROUP_START : ""}`} value={item.value} disabled={item.disabled}>
              <Show when={item.note} fallback={item.label}>
                <span class="flex min-w-54 items-baseline justify-between gap-4">
                  <span>{item.label}</span>
                  <span class="text-meta text-text-secondary">{item.note}</span>
                </span>
              </Show>
            </SelectItem>
          )}
        </For>
        <Show when={props.footer}>
          <p
            class="mt-1.5 max-w-70 border-t border-border-hairline px-3 pt-2.5 pb-1.5 text-meta text-text-muted"
            role="presentation"
          >
            {props.footer}
          </p>
        </Show>
      </SelectContent>
    </UiSelect>
  );
}
