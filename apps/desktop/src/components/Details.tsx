import type { JSX } from "@solidjs/web";
import { t } from "../i18n";

/** Everything past the one line a row may show. */
export function Details(props: { label?: string; open?: boolean; children: JSX.Element }) {
  return (
    <details class="set-more" open={props.open}>
      <summary>{props.label ?? t().settings.details}</summary>
      <div>{props.children}</div>
    </details>
  );
}
