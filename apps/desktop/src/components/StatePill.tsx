import type { ActionStateDto } from "@followgrid/protocol-ts";
import { Show } from "solid-js";
import { t } from "../i18n";
import { Icon } from "./Icon";

/** The state in words; a failure also carries an icon, to be noticed. */
export function StatePill(props: { state: ActionStateDto }) {
  return (
    <span class="badge" data-tone="status">
      <Show when={props.state === "failed"}>
        <Icon name="circle-alert" size={14} />
      </Show>
      {t().actionStates[props.state]}
    </span>
  );
}
