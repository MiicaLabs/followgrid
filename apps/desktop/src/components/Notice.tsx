import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";
import { t } from "../i18n";
import { Button } from "./Button";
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
    <div
      class="notice flex items-start gap-2 rounded-panel bg-surface-sunken px-5 py-4 text-meta text-text-primary [&>.icon]:mt-px in-[.set-list,.action-card,.review-row]:bg-transparent in-[.set-list,.action-card,.review-row]:p-0"
      id={props.id}
      role={props.role}
      title={props.title}
    >
      <Icon name="triangle-alert" size={14} />
      <Show when={props.details || props.onRetry} fallback={props.children}>
        <div class="flex min-w-0 flex-1 flex-col items-start gap-1">
          {props.children}
          <Show when={props.onRetry}>
            {(retry) => (
              <Button size="sm" onClick={() => retry()()}>
                {t().popover.retry}
              </Button>
            )}
          </Show>
          <Show when={props.details}>
            {(details) => (
              <details>
                <summary class="cursor-pointer text-text-secondary">{t().problems.details}</summary>
                <code class="mt-1 block wrap-anywhere">{details()}</code>
              </details>
            )}
          </Show>
        </div>
      </Show>
    </div>
  );
}
