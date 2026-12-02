import type { ActionStateDto } from "@followgrid/protocol-ts";
import { t } from "../i18n";

const TONES: Record<ActionStateDto, string> = {
  draft: "idle",
  pending_review: "edited",
  approved: "done",
  executed: "done",
  rejected: "idle",
  failed: "failed",
};

export function StatePill(props: { state: ActionStateDto }) {
  return (
    <span class="state-pill" data-tone={TONES[props.state]}>
      {t().actionStates[props.state]}
    </span>
  );
}
