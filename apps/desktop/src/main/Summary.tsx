import { t } from "../i18n";
import { Button } from "@ui-sdk/solid/button";
import { For, Show } from "solid-js";
import type { MeetingDto, MeetingSummaryDto, SummaryItemDto } from "@followgrid/protocol-ts";
import { Citation } from "./Citation";
import { EmptyState } from "./EmptyState";

interface SummaryProps {
  /** `null` while no summary has been stored. */
  summary: MeetingSummaryDto | null;
  /** `null` when the meeting is not in the recent list. */
  meeting: MeetingDto | null;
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
                <span>{item.text}</span>
                <Show when={item.noted}>
                  <span class="badge" data-tone="human">
                    {t().summary.noted}
                  </span>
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
  return (
    <section class="summary surface" aria-label={t().summary.title}>
      <div class="summary-head">
        <h2>{t().summary.title}</h2>
        <Show when={props.summary && props.meeting?.status === "ready"}>
          <Button data-variant="ghost" data-size="sm" onClick={props.onSummarize}>
            {t().summary.regenerate}
          </Button>
        </Show>
      </div>
      <Show
        when={props.summary}
        fallback={
          <EmptyState
            what="summary"
            meeting={props.meeting}
            onOpenSettings={props.onOpenSettings}
            onRetry={props.onSummarize}
          />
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
  );
}
