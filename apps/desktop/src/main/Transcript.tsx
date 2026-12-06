import { t } from "../i18n";
import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/solid/segmented-control";
import { createEffect, createSignal, For, Show } from "solid-js";
import type { MeetingDto, NoteDto, SegmentDto } from "@followgrid/protocol-ts";
import { Icon } from "../components/Icon";
import { Citation } from "./Citation";
import { EmptyState } from "./EmptyState";
import { UntranscribedCard } from "./Repair";
import { clock } from "./time";
import {
  laneBars,
  lineAt,
  moments,
  parseEngine,
  stripLength,
  talkShare,
  visibleLines,
  type VoiceFilter,
} from "./transcriptView";

interface TranscriptProps {
  segments: SegmentDto[];
  notes: NoteDto[];
  /** Index of the line being played, or -1. */
  active: number;
  playing: boolean;
  playedMs: number;
  /** Length of the audio once the player knows it, else 0. */
  durationMs: number;
  /** `null` when the meeting is not in the recent list. */
  meeting: MeetingDto | null;
  onSeek: (ms: number) => void;
  onOpenSettings: () => void;
  onTranscribe: () => void;
}

const kindName = (tag: string | null) => (tag === null ? "" : (t().moments.kinds[tag] ?? tag));

/** The Transcription tab: who spoke when, the lines of the call, and the markers taken during it. */
export function Transcript(props: TranscriptProps) {
  const [query, setQuery] = createSignal("");
  const [voice, setVoice] = createSignal<VoiceFilter>("all");
  const mixed = () => props.meeting?.voices_mixed ?? false;
  const total = () => stripLength(props.segments, props.durationMs);
  const share = () => talkShare(props.segments);
  const shown = () => visibleLines(props.segments, query(), mixed() ? "all" : voice());
  const marks = () => moments(props.notes);
  const engine = () => parseEngine(props.meeting?.transcript_engine ?? null);
  /** The notes whose moment falls on each line. */
  const marksOn = (line: number) => marks().filter((n) => lineAt(props.segments, n.timestamp_ms) === line);
  let root: HTMLElement | undefined;

  // The playing line follows the player into view, but only while it plays.
  createEffect(
    () => (props.playing ? props.active : -1),
    (active) => {
      if (active >= 0) root?.querySelector("[data-active]")?.scrollIntoView({ block: "nearest" });
    },
  );

  const untranscribed = () => {
    const meeting = props.meeting;
    return meeting?.status === "ready" && (meeting.transcript_state === "failed" || meeting.transcript_state === "unavailable")
      ? meeting
      : null;
  };

  const seekStrip = (event: MouseEvent) => {
    const box = event.currentTarget instanceof HTMLElement ? event.currentTarget.getBoundingClientRect() : null;
    if (box && box.width > 0) props.onSeek(Math.round(((event.clientX - box.left) / box.width) * total()));
  };

  return (
    <section class="transcript" aria-label={t().transcript.label} ref={(element) => (root = element)}>
      <Show
        when={props.segments.length > 0}
        fallback={(
          <Show
            when={untranscribed()}
            fallback={(
              <EmptyState
                what="transcript"
                meeting={props.meeting}
                onOpenSettings={props.onOpenSettings}
                onRetry={props.onTranscribe}
              />
            )}
          >
            {(meeting) => (
              <UntranscribedCard
                meeting={meeting()}
                onTranscribe={props.onTranscribe}
                onListen={() => props.onSeek(0)}
                onOpenSettings={props.onOpenSettings}
              />
            )}
          </Show>
        )}
      >
        <Show when={!mixed()}>
          <div class="overview">
            <p class="overview-legend">
              <span data-source="mic">{t().transcript.you} · {share().mic} %</span>
              <span data-source="system">{t().transcript.others} · {share().system} %</span>
              <span class="hint">{t().transcript.seekHint}</span>
            </p>
            <div class="strip" role="img" aria-label={t().transcript.strip} onClick={seekStrip}>
              <For each={["mic", "system"] as const}>
                {(source) => (
                  <span class="lane" data-source={source}>
                    <For each={laneBars(props.segments, source, total())}>
                      {(bar) => <span class="bar" style={{ left: `${bar.left * 100}%`, width: `${bar.width * 100}%` }} />}
                    </For>
                  </span>
                )}
              </For>
              <span
                class="playhead"
                style={{ left: `${total() > 0 ? Math.min(100, (props.playedMs / total()) * 100) : 0}%` }}
              />
            </div>
          </div>
        </Show>
        <div class="transcript-filters">
          <label class="search">
            <Icon name="search" size={14} />
            <input
              type="search"
              aria-label={t().transcript.searchPlaceholder}
              placeholder={t().transcript.searchPlaceholder}
              value={query()}
              onInput={(event) => setQuery(event.currentTarget.value)}
            />
          </label>
          <Show when={!mixed()}>
            <SegmentedControl
              aria-label={t().transcript.voices}
              value={voice()}
              onValueChange={(value) => setVoice(value as VoiceFilter)}
            >
              <SegmentedControlIndicator />
              <SegmentedControlItem value="all">{t().transcript.all}</SegmentedControlItem>
              <SegmentedControlItem value="mic">{t().transcript.you}</SegmentedControlItem>
              <SegmentedControlItem value="system">{t().transcript.others}</SegmentedControlItem>
            </SegmentedControl>
          </Show>
          <Show when={engine()}>
            {(current) => {
              const kind = current();
              return (
                <span class="engine">
                  {kind.kind === "local" ? t().transcript.engineLocal : t().transcript.engineCloud(kind.host)}
                </span>
              );
            }}
          </Show>
        </div>
        <Show when={mixed()}>
          <p class="hint">{t().transcript.mixed}</p>
        </Show>
        <div class="transcript-columns">
          <Show when={shown().length > 0} fallback={<p class="hint">{t().transcript.noResults}</p>}>
            <ol>
              <For each={shown()}>
                {(index) => {
                  const segment = () => props.segments[index];
                  return (
                    <Show when={segment()}>
                      {(line) => (
                        <li class="line-item">
                          <div
                            class="line"
                            data-source={mixed() ? undefined : line().source}
                            data-active={index === props.active ? "" : undefined}
                          >
                            <div class="line-head">
                              <Show when={!mixed()}>
                                <span class="speaker">{line().source === "mic" ? t().transcript.you : t().transcript.others}</span>
                              </Show>
                              <button type="button" class="line-time" onClick={() => props.onSeek(line().start_ms)}>
                                {clock(line().start_ms).padStart(5, "0")}
                              </button>
                              <Show when={index === props.active}>
                                <span class="line-playing">{t().transcript.playing}</span>
                              </Show>
                            </div>
                            <span class="line-text">{line().text}</span>
                          </div>
                          <For each={marksOn(index)}>
                            {(note) => (
                              <span class="badge" data-tone="human">
                                <Icon name="flag" size={14} />
                                {t().transcript.notedByYou(kindName(note.tag ?? "marker"))}
                              </span>
                            )}
                          </For>
                        </li>
                      )}
                    </Show>
                  );
                }}
              </For>
            </ol>
          </Show>
          <Show when={marks().length > 0}>
            <aside class="rail" aria-label={t().transcript.markers}>
              <h2>{t().transcript.markers}</h2>
              <For each={marks()}>
                {(note) => (
                  <div class="rail-card">
                    <div class="rail-kind">
                      <span>{kindName(note.tag ?? "marker")}</span>
                      <Citation atMs={note.timestamp_ms} kind={note.tag ?? "note"} onSeek={props.onSeek} />
                    </div>
                    <Show when={note.content_md.trim() !== ""}>
                      <span>{note.content_md}</span>
                    </Show>
                  </div>
                )}
              </For>
            </aside>
          </Show>
        </div>
      </Show>
    </section>
  );
}
