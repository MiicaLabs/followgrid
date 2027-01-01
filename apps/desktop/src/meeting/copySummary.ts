import type { MeetingSummaryDto } from "@followgrid/protocol-ts";
import { showMessage } from "../components/Toasts";
import { t } from "../i18n";
import { errorMessage } from "../ipc";
import { summaryText } from "./summaryText";

export const showCopied = () =>
  showMessage({ id: "copied", tone: "success", title: t().meeting.copiedTitle, text: t().meeting.copiedText });

/** Puts the summary in the clipboard as text, and says how it went. */
export async function copySummary(summary: MeetingSummaryDto) {
  try {
    await navigator.clipboard.writeText(
      summaryText(summary, {
        decisions: t().summary.decisions,
        actionItems: t().summary.actionItems,
        openQuestions: t().summary.openQuestions,
        nothing: t().summary.nothing,
      }),
    );
    showCopied();
  } catch (failure) {
    showMessage({
      id: "copied",
      tone: "error",
      title: t().summary.copyFailed,
      text: t().meeting.copyFailedText,
      details: errorMessage(failure),
    });
  }
}
