import { Button } from "@ui-sdk/solid/button";
import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";
import { t } from "../i18n";
import { Icon } from "./Icon";

interface NoticeProps {
  role: "alert" | "status";
  title?: string;
  id?: string;
  /** The raw message, folded under the sentence that words it. */
  details?: string | null;
  /** Set when trying again can work. */
  onRetry?: () => void;
  children: JSX.Element;
}

/** A message with an alert icon, so the state never rests on colour alone. */
export function Notice(props: NoticeProps) {
  return (
    <div class="notice" id={props.id} role={props.role} title={props.title}>
      <Icon name="triangle-alert" size={14} />
      <Show when={props.details || props.onRetry} fallback={props.children}>
        <div class="notice-body">
          {props.children}
          <Show when={props.onRetry}>
            {(retry) => (
              <Button data-size="sm" onClick={() => retry()()}>
                {t().popover.retry}
              </Button>
            )}
          </Show>
          <Show when={props.details}>
            {(details) => (
              <details>
                <summary>{t().problems.details}</summary>
                <code>{details()}</code>
              </details>
            )}
          </Show>
        </div>
      </Show>
    </div>
  );
}
