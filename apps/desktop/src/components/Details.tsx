import type { JSX } from "@solidjs/web";
import { t } from "../i18n";

/** The raw message of a failure, folded under the sentence that words it. */
export function Details(props: { label?: string; children: JSX.Element }) {
  return (
    <details class="text-meta text-text-secondary">
      <summary class="w-fit cursor-pointer">{props.label ?? t().settings.details}</summary>
      <div class="pt-1 wrap-anywhere select-text">{props.children}</div>
    </details>
  );
}
