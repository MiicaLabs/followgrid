import type { ActionStateDto } from "@followgrid/protocol-ts";
import { t } from "../i18n";

export function StatePill(props: { state: ActionStateDto }) {
  return (
    <span class="badge" data-tone="status">
      {t().actionStates[props.state]}
    </span>
  );
}
