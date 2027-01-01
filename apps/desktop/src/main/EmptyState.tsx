import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { createSignal, onSettled, Show } from "solid-js";
import type { MeetingStatusDto, ModelDto } from "@followgrid/protocol-ts";
import { listModels } from "../ipc";

interface EmptyStateProps {
  what: "summary" | "transcript";
  /** `null` when the meeting is not in the recent list. */
  status: MeetingStatusDto | null;
  onOpenSettings: () => void;
}

/** What this computer can do for speech: a model that loads, one that fails to, or none. */
type Speech = "local" | "broken" | "none";

const speechOf = (models: ModelDto[]): Speech => {
  const stt = models.filter((model) => model.family === "stt" && model.installed);
  if (stt.some((model) => model.load_failed)) return "broken";
  return stt.length > 0 ? "local" : "none";
};

function reason(what: EmptyStateProps["what"], status: MeetingStatusDto | null, speech: Speech): string {
  const text = t().empty[what];
  if (status === "recording") return text.recording;
  if (status === "processing" || status === "preparing") return text.processing;
  if (status === "failed") return text.failed;
  if (what === "transcript" && speech !== "none") {
    return speech === "broken" ? t().empty.transcript.modelFailed : t().empty.transcript.noSpeech;
  }
  return text.none;
}

/** Says why a part of the meeting is empty, with a way to fix it when a model could be the cause. */
export function EmptyState(props: EmptyStateProps) {
  const [speech, setSpeech] = createSignal<Speech>("none");
  // A failed listing keeps the generic message.
  onSettled(() => {
    if (props.what === "transcript") void listModels().then((models) => setSpeech(speechOf(models)), () => undefined);
  });
  const fixable = () => props.status === null || props.status === "ready";
  return (
    <div class="empty-state">
      <p class="empty">{reason(props.what, props.status, speech())}</p>
      <Show when={fixable()}>
        <Button data-variant="ghost" onClick={props.onOpenSettings}>
          {t().empty.openSettings}
        </Button>
      </Show>
    </div>
  );
}
