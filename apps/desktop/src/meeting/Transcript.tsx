import { Badge } from "../components/Badge";
import { t } from "../i18n";
import { createEffect, createSignal, For, Show } from "solid-js";
import type { MeetingDto, NoteDto, SegmentDto } from "@followgrid/protocol-ts";
import { Select } from "../components/Select";
import { Icon } from "../components/Icon";
import { EmptyState } from "./EmptyState";
import { UntranscribedCard } from "./Repair";
import { speakerLabel } from "../rules/format";
import { paddedClock } from "../rules/time";
import { lineAt, moments, parseEngine, visibleLines, type VoiceFilter } from "./transcriptView";
import type { SettingsTab } from "../settings/Settings";

interface TranscriptProps {
  segments: SegmentDto[];
  notes: NoteDto[];
  /** Index of the line being played, or -1. */
  active: number;
  playing: boolean;
  /** The moment a search found: its line comes into view once the lines are there. */
  foundMs?: number | null;
  /** `null` when the meeting is not in the recent list. */
  meeting: MeetingDto | null;
  onSeek: (ms: number) => void;
  onOpenSettings: (tab?: SettingsTab) => void;
  onTranscribe: () => void;
}

const kindName = (tag: string | null) => (tag === null ? "" : (t().moments.kinds[tag] ?? tag));

/** The Transcription tab: the lines of the call, and under each the markers taken on it. */
export function Transcript(props: TranscriptProps) {
  const [query, setQuery] = createSignal("");
  const [voice, setVoice] = createSignal<VoiceFilter>("all");
  const mixed = () => props.meeting?.voices_mixed ?? false;
  const shown = () => visibleLines(props.segments, query(), mixed() ? "all" : voice());
  const marks = () => moments(props.notes);
  const voices = () => [
    { value: "all", label: t().transcript.everyone },
    { value: "mic", label: speakerLabel("mic") },
    { value: "system", label: speakerLabel("system") },
  ];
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

  createEffect(
    () => (props.foundMs == null ? -1 : lineAt(props.segments, props.foundMs)),
    (line) => {
      if (line >= 0) root?.querySelectorAll(".line-item")[line]?.scrollIntoView({ block: "center" });
    },
  );

  const untranscribed = () => {
    const meeting = props.meeting;
    return meeting?.status === "ready" && (meeting.transcript_state === "failed" || meeting.transcript_state === "unavailable")
      ? meeting
      : null;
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
        <div class="transcript-filters">
          <label class="search">
            <Icon name="search" />
            <input
              type="search"
              aria-label={t().transcript.searchPlaceholder}
              placeholder={t().transcript.searchPlaceholder}
              value={query()}
              onInput={(event) => setQuery(event.currentTarget.value)}
            />
          </label>
          <Show when={!mixed()}>
            <Select
              label={t().transcript.voices}
              value={voice()}
              items={voices()}
              onChange={(value) => setVoice(value as VoiceFilter)}
            />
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
          <p class="text-meta text-text-secondary">{t().transcript.mixed}</p>
        </Show>
        <Show when={shown().length > 0} fallback={<p class="text-meta text-text-secondary">{t().transcript.noResults}</p>}>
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
                              <span class="speaker">{speakerLabel(line().source)}</span>
                            </Show>
                            <button type="button" class="line-time" onClick={() => props.onSeek(line().start_ms)}>
                              {paddedClock(line().start_ms)}
                            </button>
                            <Show when={index === props.active}>
                              <span class="line-playing">{t().transcript.playing}</span>
                            </Show>
                          </div>
                          <span class="line-text">{line().text}</span>
                        </div>
                        <For each={marksOn(index)}>
                          {(note) => (
                            <Badge tone="human">
                              {t().transcript.notedByYou(kindName(note.tag ?? "marker"))}
                            </Badge>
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
      </Show>
    </section>
  );
}
