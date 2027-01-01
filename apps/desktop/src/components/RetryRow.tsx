import { t } from "../i18n";
import { Button } from "./Button";

/** Something could not be read, which is not the same as having none: the sentence, then the way to try again. */
export function RetryRow(props: { text: string; class?: string; onRetry: () => void }) {
  return (
    <div class={`flex flex-wrap items-center justify-between gap-x-4 gap-y-2 ${props.class ?? ""}`}>
      <p role="alert">{props.text}</p>
      <Button size="sm" onClick={props.onRetry}>
        {t().popover.retry}
      </Button>
    </div>
  );
}
