import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";
import { t } from "../i18n";
import { Icon } from "./Icon";

interface NoticeProps {
  role: "alert" | "status";
  title?: string;
  /** The raw message, folded under the sentence that words it. */
  details?: string | null;
  children: JSX.Element;
}

/** A message with an alert icon, so the state never rests on colour alone. */
export function Notice(props: NoticeProps) {
  return (
    <div class="notice" role={props.role} title={props.title}>
      <Icon name="triangle-alert" size={14} />
      <Show when={props.details} fallback={props.children}>
        {(details) => (
          <div class="notice-body">
            {props.children}
            <details>
              <summary>{t().problems.details}</summary>
              <code>{details()}</code>
            </details>
          </div>
        )}
      </Show>
    </div>
  );
}
