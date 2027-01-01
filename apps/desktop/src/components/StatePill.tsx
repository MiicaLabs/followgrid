import type { ActionStateDto } from "@followgrid/protocol-ts";
import { t } from "../i18n";
import { stateIcon } from "../main/actionView";
import { Icon } from "./Icon";

export function StatePill(props: { state: ActionStateDto }) {
  return (
    <span class="badge" data-tone="status">
      <Icon name={stateIcon[props.state]} size={12} />
      {t().actionStates[props.state]}
    </span>
  );
}
