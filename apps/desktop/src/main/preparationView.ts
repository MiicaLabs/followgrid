import type { PreparationDto } from "@followgrid/protocol-ts";
export type StepId = "transcription" | "summary" | "indexing";
export type StepState = "done" | "running" | "waiting";

const ORDER: StepId[] = ["transcription", "summary", "indexing"];
const STAGES = { transcribing: 0, summarizing: 1, indexing: 2 } as const;

/** How far each of the three preparation steps (transcribe, summarize, index) has come, 0 to 1. */
export function preparationSteps(preparation: PreparationDto): [number, number, number] {
  if (preparation.stage === "summarizing") return [1, 0.5, 0];
  if (preparation.stage === "indexing") return [1, 1, 0.5];
  const done = preparation.total_ms > 0 ? Math.min(1, preparation.done_ms / preparation.total_ms) : 0;
  return [done, 0, 0];
}

/** The three post-call steps in order: those before the current stage are done, those after wait. */
export function steps(preparation: PreparationDto): { id: StepId; state: StepState; fill: number }[] {
  const current = STAGES[preparation.stage];
  const fills = preparationSteps(preparation);
  return ORDER.map((id, index) => ({
    id,
    state: index < current ? "done" : index === current ? "running" : "waiting",
    fill: index < current ? 1 : (fills[index] ?? 0),
  }));
}

/** Whole percent of the audio transcribed so far. */
export const transcribedPercent = (preparation: PreparationDto) =>
  preparation.total_ms > 0 ? Math.min(100, Math.floor((preparation.done_ms / preparation.total_ms) * 100)) : 0;

/** What to say of the time left: nothing before the first chunk, "almost" under a minute, else the time. */
export function timeLeft(preparation: PreparationDto): { kind: "left"; ms: number } | { kind: "almost" } | null {
  if (preparation.stage !== "transcribing" || preparation.eta_ms === null) return null;
  return preparation.eta_ms < 60_000 ? { kind: "almost" } : { kind: "left", ms: preparation.eta_ms };
}
