import { t } from "../i18n";
import { Icon } from "../components/Icon";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "@ui-sdk/solid/menu";
import { createSignal, For, onCleanup, Show } from "solid-js";
import type { AiSettingsDto, MeetingDto, MeetingSummaryDto, SummaryItemDto } from "@followgrid/protocol-ts";
import { Citation } from "./Citation";
import { EmptyState } from "./EmptyState";
import { PreparationCard, WritingSummary } from "./Preparation";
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
}

function Section(props: { title: string; items: SummaryItemDto[]; onSeek: (ms: number) => void }) {
  return (
    <section class="summary-section">
      <h3>{props.title}</h3>
      <Show when={props.items.length > 0} fallback={<p class="hint">{t().summary.nothing}</p>}>
        <ul>
          <For each={props.items}>
            {(item) => (
              <li data-human={item.noted ? "" : undefined}>
                <span class="item-text">{item.text}</span>
                <span class="citations">
                  <For each={item.citations}>
                    {(citation) => (
                      <Citation atMs={citation.at_ms} kind={citation.kind} onSeek={props.onSeek} />
                    )}
                  </For>
                </span>
                <Show when={item.noted}>
                  <span class="badge" data-tone="human">
                    {t().summary.noted}
                  </span>
                </Show>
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
  const [status, setStatus] = createSignal<"copied" | "failed" | null>(null);
  let timer: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(timer));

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
      setStatus("copied");
    } catch {
      setStatus("failed");
    }
    clearTimeout(timer);
    timer = setTimeout(() => setStatus(null), 2000);
  };

  const preparation = () => props.meeting?.preparation ?? null;
  // The summary is still to come: the steps and placeholders stand in for it.
  const failed = () =>
    props.meeting?.status === "ready" && props.meeting.summary_state === "failed" ? props.meeting : null;
  const writing = () => props.meeting?.summary_state === "pending" && preparation() !== null;

  return (
    <Show
      when={preparation()?.stage !== "transcribing" || !preparation()}
      fallback={<PreparationCard preparation={preparation()!} settings={props.settings} />}
    >
    <section class="summary surface" aria-label={t().summary.title}>
      <div class="summary-head">
        <Icon name="sparkles" />
        <h2>{t().summary.title}</h2>
        <span class="badge">
          <Icon name="sparkles" size={12} />
          {t().summary.aiBadge}
        </span>
        <span class="hint" role="status">
          {status() === "copied" ? t().summary.copied : status() === "failed" ? t().summary.copyFailed : ""}
        </span>
        <Show when={props.summary}>
          <Menu onAction={(value) => (value === "copy" ? void copy() : props.onSummarize())}>
            <MenuTrigger class="icon-button" aria-label={t().summary.menu}>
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
            when={writing() && preparation()}
            fallback={
              <Show
                when={failed()}
                fallback={
                  <EmptyState
                    what="summary"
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
            {(current) => <WritingSummary preparation={current()} settings={props.settings} />}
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
              <p class="hint">{t().summary.truncated}</p>
            </Show>
          </>
        )}
      </Show>
    </section>
    </Show>
  );
}
