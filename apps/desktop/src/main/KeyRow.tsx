import { Button } from "@ui-sdk/solid/button";
import { Input } from "@ui-sdk/solid/input";
import { createSignal, Show } from "solid-js";
import { Icon } from "../components/Icon";
import { t } from "../i18n";
import { type Failure, FieldError, SettingRow } from "./SettingRow";

/** A provider's key: a state once it is stored, a field to add or replace it otherwise. */
export function KeyRow(props: {
  id: string;
  provider: string;
  /** What the key is used for. */
  use: string;
  /** What the provider may do with what it is sent. */
  warning?: string;
  stored: boolean;
  busy: boolean;
  error?: Failure;
  onSave: (key: string) => Promise<boolean>;
  onRemove: () => Promise<boolean>;
}) {
  const [key, setKey] = createSignal("");
  const [replacing, setReplacing] = createSignal(false);
  const editing = () => !props.stored || replacing();
  let input: HTMLInputElement | undefined;
  let replace: HTMLButtonElement | undefined;
  // The button that was used leaves the page, so the focus moves to what took its place.
  const focusSoon = (element: () => HTMLElement | undefined) => requestAnimationFrame(() => element()?.focus());
  const close = () => {
    setKey("");
    setReplacing(false);
    focusSoon(() => replace);
  };

  return (
    <SettingRow
      id={props.id}
      label={props.provider}
      help={editing() ? `${props.use} ${t().ai.keyKept}` : props.use}
      below={
        <>
          <Show when={props.warning}>
            <p class="field-warning">
              <Icon name="triangle-alert" size={14} />
              {props.warning}
            </p>
          </Show>
          <Show when={props.error}>{(error) => <FieldError id={`${props.id}-error`} failure={error()} />}</Show>
        </>
      }
    >
      <span class="set-key" role="status">
        <Show when={!editing()}>
          <Icon name="lock" size={14} />
          {t().ai.keyStored}
        </Show>
      </span>
      <Show
        when={editing()}
        fallback={
          <>
            <Button
              ref={(element: HTMLButtonElement) => (replace = element)}
              type="button"
              data-size="sm"
              aria-describedby={props.id}
              disabled={props.busy}
              onClick={() => {
                setReplacing(true);
                focusSoon(() => input);
              }}
            >
              {t().ai.replaceKey}
            </Button>
            <Button
              type="button"
              data-variant="ghost"
              data-size="sm"
              aria-describedby={props.id}
              disabled={props.busy}
              onClick={async () => {
                if (await props.onRemove()) focusSoon(() => input);
              }}
            >
              {t().ai.removeKey}
            </Button>
          </>
        }
      >
        <form
          class="set-control"
          onSubmit={async (event: SubmitEvent) => {
            event.preventDefault();
            if (await props.onSave(key())) close();
          }}
        >
          <Input
            ref={(element: HTMLInputElement) => (input = element)}
            type="password"
            autocomplete="off"
            placeholder={t().ai.apiKey}
            value={key()}
            disabled={props.busy}
            aria-labelledby={props.id}
            aria-invalid={props.error ? "true" : undefined}
            aria-describedby={props.error ? `${props.id}-help ${props.id}-error` : `${props.id}-help`}
            onValueChange={setKey}
          />
          <Button type="submit" data-variant="solid" disabled={props.busy}>
            {t().ai.saveKey}
          </Button>
          <Show when={replacing()}>
            <Button type="button" data-variant="ghost" onClick={close}>
              {t().ai.cancelKey}
            </Button>
          </Show>
        </form>
      </Show>
    </SettingRow>
  );
}
