import type { ActionStateDto } from "@followgrid/protocol-ts";
import { Show } from "solid-js";
import { language, t } from "../i18n";
import { timeOfDay } from "../rules/time";
import { Badge } from "./Badge";
import { Icon } from "./Icon";

/** The state in words; an approval taken on this page also says when. */
export function stateWords(state: ActionStateDto, at?: number): string {
  if (state !== "approved" || at === undefined) return t().actionStates[state];
  return t().actions.approvedAt(timeOfDay(at, language()));
}

/** The state in words; a failure also carries an icon, to be noticed. */
export function StatePill(props: { state: ActionStateDto; at?: number }) {
  return (
    <Badge>
      <Show when={props.state === "failed"}>
        <Icon name="circle-alert" size={14} />
      </Show>
      {stateWords(props.state, props.at)}
    </Badge>
  );
}
