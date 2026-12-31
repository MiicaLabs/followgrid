import { Badge } from "../components/Badge";
import { ICON_BUTTON } from "../components/Button";
import { Menu, MenuContent, MenuTrigger } from "../components/Menu";
import { language, t } from "../i18n";
import { Icon } from "../components/Icon";
import { For, Show } from "solid-js";
import type { AiSettingsDto, MeetingDto, MeetingSummaryDto, SummaryItemDto } from "@followgrid/protocol-ts";
import { Citation } from "../components/Citation";
import { EmptyState } from "./EmptyState";
import { ITEM, ITEM_TEXT } from "./item";
import { PreparationCard } from "./Preparation";
import { SummaryFailed } from "./Repair";
import { SummaryMenuItems } from "./SummaryMenuItems";
import { distinctMoments } from "./summaryText";

interface SummaryProps {
  /** `null` while no summary has been stored. */
  summary: MeetingSummaryDto | null;
  /** `null` when the meeting is not in the recent list. */
  meeting: MeetingDto | null;
  /** `null` until read; the provider and language shown while the summary is written. */
  settings: AiSettingsDto | null;
  onSeek: (ms: number) => void;
  onOpenSettings: () => void;
  /** An entry of the summary's menu. */
  onMenu: (value: string) => void;
  onSummarize: () => void;
  onDelete: () => void;
  /** `false` when there is no transcript and no note to summarize. */
  material?: boolean;
}

function Section(props: { title: string; items: SummaryItemDto[]; onSeek: (ms: number) => void }) {
  return (
    <section>
      <h3 class="pb-2 text-label text-text-secondary">{props.title}</h3>
      <ul class="m-0 list-none p-0">
        <For each={props.items}>
          {(item) => (
            <li class={ITEM}>
              <span class={ITEM_TEXT}>{item.text}</span>
              <Show when={item.noted}>
                <Badge tone="human">{t().summary.noted}</Badge>
              </Show>
              <Show when={item.citations.length > 0}>
                <span class="inline-flex flex-wrap gap-1">
                  <For each={distinctMoments(item.citations)}>
                    {(citation) => <Citation atMs={citation.at_ms} kind={citation.kind} onSeek={props.onSeek} />}
                  </For>
                </span>
              </Show>
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}

/** The written summary: the overview, the parts that hold something, then one line for those that do not. */
function Written(props: { summary: MeetingSummaryDto; onSeek: (ms: number) => void }) {
  const sections = () => [
    { title: t().summary.decisions, one: t().summary.one.decision, items: props.summary.decisions },
    { title: t().summary.actionItems, one: t().summary.one.actionItem, items: props.summary.action_items },
    { title: t().summary.openQuestions, one: t().summary.one.openQuestion, items: props.summary.open_questions },
  ];
  const missing = () => sections().filter((section) => section.items.length === 0).map((section) => section.one);
  return (
    <>
      <p class="text-lead">{props.summary.overview}</p>
      <For each={sections().filter((section) => section.items.length > 0)}>
        {(section) => <Section title={section.title} items={section.items} onSeek={props.onSeek} />}
      </For>
      <Show when={missing().length > 0}>
        <p class="text-text-muted">
          {t().summary.noneOf(new Intl.ListFormat(language(), { type: "disjunction" }).format(missing()))}
        </p>
      </Show>
      <Show when={props.summary.truncated}>
        <p class="text-meta text-text-muted">{t().summary.truncated}</p>
      </Show>
    </>
  );
}

/** The summary of a meeting, or what stands in its place. Its text comes from a model and is never read as markup. */
export function Summary(props: SummaryProps) {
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
                  onDelete={props.onDelete}
                />
              }
            >
              {(meeting) => (
                <SummaryFailed
                  meeting={meeting()}
                  settings={props.settings}
                  onRegenerate={props.onSummarize}
                  onOpenSettings={props.onOpenSettings}
                />
              )}
            </Show>
          }
        >
          {(summary) => (
            <section class="flex flex-col gap-6" aria-label={t().summary.title}>
              <div class="-mb-2 flex items-center justify-between gap-4">
                <h2 class="text-section">{t().summary.title}</h2>
                <span class="flex items-center gap-1.5 text-meta text-text-muted">
                  {t().summary.aiBadge}
                  <Menu onAction={(value) => props.onMenu(value as string)}>
                    <MenuTrigger class={ICON_BUTTON} aria-label={t().summary.menu}>
                      <Icon name="ellipsis" size={18} />
                    </MenuTrigger>
                    <MenuContent>
                      <SummaryMenuItems ready={props.meeting?.status === "ready"} />
                    </MenuContent>
                  </Menu>
                </span>
              </div>
              <Written summary={summary()} onSeek={props.onSeek} />
            </section>
          )}
        </Show>
      </Show>
    </Show>
  );
}
