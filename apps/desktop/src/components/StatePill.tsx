import type { ActionStateDto } from "@followgrid/protocol-ts";
import { Show } from "solid-js";
import { language, t } from "../i18n";
import { Icon } from "./Icon";

/** The state in words; an approval taken on this page also says when. */
export function stateWords(state: ActionStateDto, at?: number): string {
  if (state !== "approved" || at === undefined) return t().actionStates[state];
  return t().actions.approvedAt(new Date(at).toLocaleTimeString(language(), { hour: "2-digit", minute: "2-digit" }));
}

/** The state in words; a failure also carries an icon, to be noticed. */
export function StatePill(props: { state: ActionStateDto; at?: number }) {
  return (
    <span class="badge" data-tone="status">
      <Show when={props.state === "failed"}>
        <Icon name="circle-alert" size={14} />
      </Show>
      {stateWords(props.state, props.at)}
    </span>
  );
}
