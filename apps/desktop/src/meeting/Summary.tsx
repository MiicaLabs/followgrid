import { Badge } from "../components/Badge";
import { ICON_BUTTON } from "../components/Button";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "../components/Menu";
import { t } from "../i18n";
import { Icon } from "../components/Icon";
import { showMessage } from "../components/Toasts";
import { For, Show } from "solid-js";
import type { AiSettingsDto, MeetingDto, MeetingSummaryDto, SummaryItemDto } from "@followgrid/protocol-ts";
import { errorMessage } from "../ipc";
import { Citation } from "../components/Citation";
import { EmptyState } from "./EmptyState";
import { PreparationCard } from "./Preparation";
import { SummaryFailed } from "./Repair";
import { summaryText } from "./summaryText";

interface SummaryProps {
  /** `null` while no summary has been stored. */
  summary: MeetingSummaryDto | null;
  /** `null` when the meeting is not in the recent list. */
  meeting: MeetingDto | null;
  /** `null` until read; the provider and language shown while the summary is written. */
  settings: AiSettingsDto | null;
  onSeek: (ms: number) => void;
  onOpenSettings: () => void;
  onSummarize: () => void;
  /** `false` when there is no transcript and no note to summarize. */
  material?: boolean;
}

function Section(props: { title: string; items: SummaryItemDto[]; onSeek: (ms: number) => void }) {
  return (
    <section class="summary-section">
      <h3 class="text-control">{props.title}</h3>
      <Show when={props.items.length > 0} fallback={<p class="text-meta text-text-secondary">{t().summary.nothing}</p>}>
        <ul>
          <For each={props.items}>
            {(item) => (
              <li>
                <span class="item-text">{item.text}</span>
                <Show when={item.noted}>
                  <Badge tone="human">
                    {t().summary.noted}
                  </Badge>
                </Show>
                <span class="citations">
                  <For each={item.citations}>
                    {(citation) => (
                      <Citation atMs={citation.at_ms} kind={citation.kind} onSeek={props.onSeek} />
                    )}
                  </For>
                </span>
              </li>
            )}
          </For>
        </ul>
      </Show>
    </section>
  );
}

/** Every string here comes from a model and is shown as text, never as markup. */
export function Summary(props: SummaryProps) {
  const copy = async () => {
    const summary = props.summary;
    if (!summary) return;
    try {
      await navigator.clipboard.writeText(
        summaryText(summary, {
          decisions: t().summary.decisions,
          actionItems: t().summary.actionItems,
          openQuestions: t().summary.openQuestions,
          nothing: t().summary.nothing,
        }),
      );
      showMessage({ id: "copied", tone: "success", title: t().meeting.copiedTitle, text: t().meeting.copiedText });
    } catch (failure) {
      showMessage({
        id: "copied",
        tone: "error",
        title: t().summary.copyFailed,
        text: t().meeting.copyFailedText,
        details: errorMessage(failure),
      });
    }
  };

  const preparation = () => props.meeting?.preparation ?? null;
  // One progress design until there is something to read.
  const progress = () => {
    const current = preparation();
    const waiting = current?.stage === "transcribing" || (props.meeting?.summary_state === "pending" && !props.summary);
    return waiting ? current : null;
  };
  // While the call is recorded there is no summary to announce: the notes come first.
  const absent = () => props.meeting?.status === "recording" && !props.summary;
  const failed = () =>
    props.meeting?.status === "ready" && props.meeting.summary_state === "failed" ? props.meeting : null;

  return (
    <Show when={!absent()}>
    <Show when={!progress()} fallback={<PreparationCard preparation={progress()!} settings={props.settings} />}>
    <section class="summary" aria-label={t().summary.title}>
      <div class="summary-head">
        <h2 class="text-heading">{t().summary.title}</h2>
        <span class="text-meta text-text-secondary">{t().summary.aiBadge}</span>
        <Show when={props.summary}>
          <Menu onAction={(value) => (value === "copy" ? void copy() : props.onSummarize())}>
            <MenuTrigger class={ICON_BUTTON} aria-label={t().summary.menu}>
              <Icon name="ellipsis" />
            </MenuTrigger>
            <MenuContent>
              <Show when={props.meeting?.status === "ready"}>
                <MenuItem value="regenerate">{t().summary.regenerate}</MenuItem>
              </Show>
              <MenuItem value="copy">{t().summary.copy}</MenuItem>
            </MenuContent>
          </Menu>
        </Show>
      </div>
      <Show
        when={props.summary}
        fallback={
          <Show
            when={failed()}
            fallback={
              <EmptyState
                what="summary"
                material={props.material}
                meeting={props.meeting}
                onOpenSettings={props.onOpenSettings}
                onRetry={props.onSummarize}
              />
            }
          >
            {(meeting) => (
              <SummaryFailed
                meeting={meeting()}
                settings={props.settings}
                onRegenerate={props.onSummarize}
                onChangeProvider={props.onOpenSettings}
              />
            )}
          </Show>
        }
      >
        {(summary) => (
          <>
            <p class="overview">{summary().overview}</p>
            <Section title={t().summary.decisions} items={summary().decisions} onSeek={props.onSeek} />
            <Section title={t().summary.actionItems} items={summary().action_items} onSeek={props.onSeek} />
            <Section title={t().summary.openQuestions} items={summary().open_questions} onSeek={props.onSeek} />
            <Show when={summary().truncated}>
              <p class="text-meta text-text-secondary">{t().summary.truncated}</p>
            </Show>
          </>
        )}
      </Show>
    </section>
    </Show>
    </Show>
  );
}
