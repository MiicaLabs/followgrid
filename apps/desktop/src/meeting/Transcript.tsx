import { Badge } from "../components/Badge";
import { Button } from "../components/Button";
import { Input } from "../components/Field";
import { Notice } from "../components/Notice";
import { t } from "../i18n";
import { createEffect, createMemo, createSignal, For, Show } from "solid-js";
import type { MeetingDto, NoteDto, SegmentDto } from "@followgrid/protocol-ts";
import { Select } from "../components/Select";
import { Icon } from "../components/Icon";
import { EmptyState } from "./EmptyState";
import { UntranscribedCard } from "./Repair";
import { speakerLabel } from "../rules/format";
import { clock, paddedClock } from "../rules/time";
import { lineAt, matchPieces, moments, turns, visibleLines, type VoiceFilter } from "./transcriptView";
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
  onDelete: () => void;
}

const kindName = (tag: string | null) => (tag === null ? "" : (t().moments.kinds[tag] ?? tag));

/** The Transcription tab: the turns of the call, and under each the markers taken in it. */
export function Transcript(props: TranscriptProps) {
  const [query, setQuery] = createSignal("");
  const [voice, setVoice] = createSignal<VoiceFilter>("all");
  const mixed = () => props.meeting?.voices_mixed ?? false;
  const searched = () => query().trim();
  const shown = createMemo(() => visibleLines(props.segments, searched(), mixed() ? "all" : voice()));
  const spoken = createMemo(() => turns(props.segments, shown(), mixed()));
  const marks = () => moments(props.notes);
  const voices = () => [
    { value: "all", label: t().transcript.everyone },
    { value: "mic", label: speakerLabel("mic") },
    { value: "system", label: speakerLabel("system") },
  ];
  /** The notes whose moment falls on each line. */
  const marksOn = (line: number) => marks().filter((n) => lineAt(props.segments, n.timestamp_ms) === line);
  let root: HTMLElement | undefined;

  /** A click plays from the line under it. A drag that selects words does not. */
  const play = (event: MouseEvent, first: number) => {
    const target = event.target as Element;
    if (!target.closest("button") && String(getSelection()) !== "") return;
    const line = Number(target.closest<HTMLElement>("[data-line]")?.dataset.line ?? first);
    props.onSeek(props.segments[line]!.start_ms);
  };

  const clear = () => {
    setQuery("");
    root?.querySelector<HTMLElement>("input[type=search]")?.focus();
  };

  // The playing line follows the player into view, but only while it plays.
  createEffect(
    () => (props.playing ? props.active : -1),
    (active) => {
      if (active >= 0) root?.querySelector("[data-playing]")?.scrollIntoView({ block: "nearest" });
    },
  );

  createEffect(
    () => (props.foundMs == null ? -1 : lineAt(props.segments, props.foundMs)),
    (line) => {
      if (line >= 0) root?.querySelector(`[data-line="${line}"]`)?.scrollIntoView({ block: "center" });
    },
  );

  const untranscribed = () => {
    const meeting = props.meeting;
    return meeting?.status === "ready" && (meeting.transcript_state === "failed" || meeting.transcript_state === "unavailable")
      ? meeting
      : null;
  };

  return (
    <section class="flex flex-col gap-3.5" aria-label={t().transcript.label} ref={(element) => (root = element)}>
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
                onDelete={props.onDelete}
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
        <div class="flex flex-wrap gap-3">
          <label class="relative min-w-0 flex-[1_1_16rem]">
            <span class="pointer-events-none absolute top-3 left-3.25 flex">
              <Icon name="search" />
            </span>
            <Input
              class="h-10! w-full pl-9.5! [&::-webkit-search-cancel-button]:hidden"
              type="search"
              aria-label={t().transcript.searchPlaceholder}
              placeholder={t().transcript.searchPlaceholder}
              value={query()}
              onInput={(event: InputEvent) => setQuery((event.currentTarget as HTMLInputElement).value)}
            />
          </label>
          <Show when={!mixed()}>
            <div class="grid w-52.5">
              <Select
                label={t().transcript.voices}
                value={voice()}
                items={voices()}
                onChange={(value) => setVoice(value as VoiceFilter)}
              />
            </div>
          </Show>
        </div>
        <Show when={mixed()}>
          <Notice role="status">{t().transcript.mixed}</Notice>
        </Show>
        <Show
          when={shown().length > 0}
          fallback={
            <p class="flex flex-wrap items-center gap-2" role="status">
              {searched() ? t().transcript.noMatch(searched()) : t().transcript.noResults}
              <Show when={searched()}>
                <Button size="sm" onClick={clear}>
                  {t().transcript.clear}
                </Button>
              </Show>
            </p>
          }
        >
          <Show when={searched()}>
            <p class="text-meta text-text-muted" role="status">
              {t().transcript.found(shown().length)}
            </p>
          </Show>
          {/* The words start on the column's edge; the fill of the played turn reaches past it. */}
          <ol class="-mx-4.5 list-none p-0 my-0">
            <For each={spoken()}>
              {(turn) => {
                const first = turn[0]!;
                const played = () => turn.some((line) => line.index === props.active);
                const marked = () => turn.flatMap((line) => marksOn(line.index));
                return (
                  <li>
                    <div
                      class="cursor-pointer rounded-group px-4.5 py-3.5 hover:bg-fill-hover data-active:bg-surface-sunken"
                      data-active={played() ? "" : undefined}
                      onClick={(event) => play(event, first.index)}
                    >
                      <div class="flex items-center gap-2 pb-1 text-label">
                        <Show when={!mixed()}>
                          <span
                            class={`size-2.25 flex-none rounded-full ${first.segment.source === "mic" ? "bg-audio-me" : "bg-audio-system"}`}
                          />
                          {speakerLabel(first.segment.source)}
                        </Show>
                        <button
                          type="button"
                          class="cursor-pointer border-0 bg-transparent p-0 font-geist-mono text-time text-text-muted hover:text-text-primary focus-visible:outline-offset-2"
                          aria-label={t().citation.playFrom(clock(first.segment.start_ms), t().citation.kinds.segment!)}
                        >
                          {paddedClock(first.segment.start_ms)}
                        </button>
                        <Show when={played()}>
                          <span class="sr-only">{t().transcript.playing}</span>
                        </Show>
                      </div>
                      <For each={turn}>
                        {(line) => (
                          // Following the player must not leave the line under the header or behind the player bar.
                          <p
                            class="scroll-mt-20 scroll-mb-24 wrap-anywhere"
                            data-line={line.index}
                            data-playing={line.index === props.active ? "" : undefined}
                          >
                            <For each={matchPieces(line.segment.text, searched())}>
                              {(piece) => (piece.match ? <strong class="text-strong">{piece.text}</strong> : piece.text)}
                            </For>
                          </p>
                        )}
                      </For>
                    </div>
                    <Show when={marked().length > 0}>
                      <p class="flex flex-wrap gap-1.5 px-4.5 pt-1.5 pb-2">
                        <For each={marked()}>
                          {(note) => <Badge tone="human">{t().transcript.notedByYou(kindName(note.tag ?? "marker"))}</Badge>}
                        </For>
                      </p>
                    </Show>
                  </li>
                );
              }}
            </For>
          </ol>
        </Show>
      </Show>
    </section>
  );
}
