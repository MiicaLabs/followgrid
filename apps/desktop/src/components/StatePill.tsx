import type { ActionStateDto } from "@followgrid/protocol-ts";

const STATES: Record<ActionStateDto, { label: string; tone: string }> = {
  draft: { label: "Draft", tone: "idle" },
  pending_review: { label: "Proposed", tone: "edited" },
  approved: { label: "Approved", tone: "done" },
  executed: { label: "Executed", tone: "done" },
  rejected: { label: "Rejected", tone: "idle" },
  failed: { label: "Failed", tone: "failed" },
};

export function StatePill(props: { state: ActionStateDto }) {
  return (
    <span class="state-pill" data-tone={STATES[props.state].tone}>
      {STATES[props.state].label}
    </span>
  );
}
