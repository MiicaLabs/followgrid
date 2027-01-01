import type { MeetingDto } from "@followgrid/protocol-ts";
import { createSignal, For, onSettled, Show } from "solid-js";
import { AudioOrb } from "../components/AudioOrb";
import { Button } from "../components/Button";
import { CARD } from "../components/card";
import { Citation } from "../components/Citation";
import { RecDot } from "../components/RecDot";
import { RetryRow } from "../components/RetryRow";
import { language, t } from "../i18n";
import { displayTitle } from "../rules/format";
import { clock, fullDate } from "../rules/time";
import type { Digest } from "../sidebar/digest";
import { LatestMeeting } from "./LatestMeeting";
import { RecordHint } from "./RecordHint";
import { takeaways } from "./takeaways";

interface HomeProps {
  /** The recent meetings, the latest first. */
  meetings: MeetingDto[];
  digests: Map<string, Digest>;
  /** How long the call being recorded has run; null when there is none. */
  liveMs: number | null;
  paused: boolean;
  /** Set when the meetings could not be read: reads them again. */
  onRetryList?: () => void;
  onRecord: (event: MouseEvent) => void;
  onOpenLive: () => void;
  onOpen: (id: string) => void;
  onPlay: (id: string, ms: number) => void;
}

/** No meeting is open: the latest one, the button that records, and what the last calls decided. */
export function Home(props: HomeProps) {
  const [now, setNow] = createSignal(Date.now());
  // The window stays open for days: coming back to it brings the date up to date.
  onSettled(() => {
    const refresh = () => setNow(Date.now());
    window.addEventListener("focus", refresh);
    return () => window.removeEventListener("focus", refresh);
  });
  const latest = () => props.meetings.find((meeting) => meeting.status !== "recording");
  const kept = () => takeaways(props.meetings, props.digests);
  return (
    // While the sidebar is hidden, its buttons lie just above the date; during a call they have their own line.
    <div class="mx-auto flex w-full max-w-225 flex-col gap-9 [.layout[data-collapsed]:not([data-live])_&]:pt-8">
      <h1 class="text-display">{fullDate(now(), now(), language())}</h1>
      <div class="grid items-center gap-9 @min-[640px]/detail:grid-cols-[minmax(0,1.6fr)_minmax(0,1fr)]">
        <Show
          when={!props.onRetryList}
          fallback={
            <div class={CARD}>
              <RetryRow text={t().sidebar.unreadable} onRetry={() => props.onRetryList?.()} />
            </div>
          }
        >
          <Show when={latest()}>
            {(meeting) => (
              <LatestMeeting
                meeting={meeting()}
                digest={props.digests.get(meeting().id)}
                onOpen={() => props.onOpen(meeting().id)}
              />
            )}
          </Show>
        </Show>
        <div class="flex flex-col items-center gap-4.5 text-center text-balance">
          <AudioOrb share={42} size={184} state={props.liveMs !== null && !props.paused ? "recording" : undefined} />
          <Show
            when={props.liveMs !== null}
            fallback={
              <>
                <Button variant="solid" size="lg" onClick={props.onRecord}>
                  <RecDot />
                  {t().sidebar.newRecording}
                </Button>
                <RecordHint />
              </>
            }
          >
            <Button size="lg" title={t().actions.openMeeting} onClick={props.onOpenLive}>
              <RecDot state={props.paused ? "paused" : "recording"} />
              {props.paused ? t().popover.paused : t().popover.recording}
              <time class="font-geist-mono">{clock(props.liveMs ?? 0)}</time>
            </Button>
          </Show>
        </div>
      </div>
      <Show when={kept().length > 0}>
        <section>
          <h2 class="pb-3 text-label text-text-secondary">{t().home.takeaways}</h2>
          <ul class="m-0 list-none p-0">
            <For each={kept()}>
              {(item) => (
                <li class="flex items-start justify-between gap-4 border-t border-border-hairline py-3">
                  <div class="min-w-0 wrap-anywhere">
                    <p>{item.text}</p>
                    <p class="text-meta text-text-muted">
                      {t().home.kinds[item.kind]}. {displayTitle(item.meeting.title, item.meeting.started_at_ms)}
                    </p>
                  </div>
                  <Show when={item.atMs !== null}>
                    <Citation atMs={item.atMs!} kind={item.kind} onSeek={(ms) => props.onPlay(item.meeting.id, ms)} />
                  </Show>
                </li>
              )}
            </For>
          </ul>
        </section>
      </Show>
    </div>
  );
}
