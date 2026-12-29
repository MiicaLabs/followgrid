// The parts of the meeting page as they were, frozen for the "Avant" sides. Their styles are in before-meeting.css.
import { Button } from "@ui-sdk/solid/button";
import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/solid/segmented-control";
import { For, Show } from "solid-js";
import { Icon } from "../../components/Icon";
import { t } from "../../i18n";
import { Citation } from "../../main/Citation";
import { clock } from "../../main/time";
import { laneBars, lineAt, moments, talkShare } from "../../main/transcriptView";
import { DURATION, NOTES, SEGMENTS } from "./data";

const SOURCES = ["mic", "system"] as const;
const name = (source: string) => (source === "mic" ? t().transcript.you : t().transcript.others);
const kind = (tag: string | null) => t().moments.kinds[tag ?? "marker"] ?? tag ?? "";
const nothing = () => undefined;

/** The banner shown in a narrow window, where the rail did not fit. */
export const BeforeBanner = () => (
  <section class="actions-banner">
    <strong class="actions-banner-title">{t().actions.bannerWaiting(2)}</strong>
    <span class="actions-banner-kinds">
      {t().actions.bannerKinds.email} · {t().actions.bannerKinds.task}
    </span>
    <Button data-size="sm">Ouvrir</Button>
  </section>
);

/** The summary card with no summary yet: while the call was recorded, and while it was written. */
export function BeforeSummary(props: { writing?: boolean }) {
  return (
    <section class="summary surface">
      <div class="summary-head">
        <h2>Compte rendu</h2>
        <span class="hint">Généré par IA</span>
      </div>
      <Show when={props.writing} fallback={<p class="hint">Le compte rendu apparaît après l'appel.</p>}>
        <ul class="writing-steps">
          <li>
            <Icon name="check" size={14} />
            <span>Transcription terminée</span>
          </li>
          <li data-state="running">
            <span class="step-dot" />
            <span>Compte rendu : synthèse en français…</span>
          </li>
          <li data-state="waiting">
            <span class="step-dot" />
            <span>Recherche par sens en attente</span>
          </li>
        </ul>
        <div class="writing-skeleton">
          <For each={["100%", "92%", "64%"]}>{(width) => <span style={{ width }} />}</For>
        </div>
        <p class="hint">Vos notes restent modifiables pendant la génération. Elles ne seront jamais écrasées.</p>
      </Show>
    </section>
  );
}

/** The Transcription tab: strip, segmented filter, lines and the markers rail. */
export function BeforeTranscript() {
  const share = talkShare(SEGMENTS);
  const marks = moments(NOTES);
  return (
    <section class="transcript">
      <div class="speech-overview">
        <div class="overview-legend">
          <For each={SOURCES}>
            {(source) => (
              <span data-source={source}>
                {name(source)} · {share[source]} %
              </span>
            )}
          </For>
          <span class="hint">{t().transcript.seekHint}</span>
        </div>
        <div class="strip">
          <For each={SOURCES}>
            {(source) => (
              <span class="lane" data-source={source}>
                <For each={laneBars(SEGMENTS, source, DURATION)}>
                  {(bar) => <span class="bar" style={{ left: `${bar.left * 100}%`, width: `${bar.width * 100}%` }} />}
                </For>
              </span>
            )}
          </For>
          <span class="playhead" style={{ left: `${(252_000 / DURATION) * 100}%` }} />
        </div>
      </div>
      <div class="transcript-filters">
        <label class="search">
          <Icon name="search" />
          <input type="search" placeholder={t().transcript.searchPlaceholder} />
        </label>
        <SegmentedControl value="all">
          <SegmentedControlIndicator />
          <SegmentedControlItem value="all">Tous</SegmentedControlItem>
          <SegmentedControlItem value="mic">{t().transcript.you}</SegmentedControlItem>
          <SegmentedControlItem value="system">{t().transcript.others}</SegmentedControlItem>
        </SegmentedControl>
        <span class="engine">{t().transcript.engineLocal}</span>
      </div>
      <div class="transcript-columns">
        <ol>
          <For each={SEGMENTS}>
            {(line, index) => (
              <li class="line-item">
                <div class="line" data-source={line.source} data-active={index() === 1 ? "" : undefined}>
                  <div class="line-head">
                    <span class="speaker">{name(line.source)}</span>
                    <button type="button" class="line-time">
                      {clock(line.start_ms).padStart(5, "0")}
                    </button>
                    <Show when={index() === 1}>
                      <span class="line-playing">{t().transcript.playing}</span>
                    </Show>
                  </div>
                  <span class="line-text">{line.text}</span>
                </div>
                <For each={marks.filter((note) => lineAt(SEGMENTS, note.timestamp_ms) === index())}>
                  {(note) => (
                    <span class="badge" data-tone="human">
                      {t().transcript.notedByYou(kind(note.tag))}
                    </span>
                  )}
                </For>
              </li>
            )}
          </For>
        </ol>
        <aside class="rail">
          <h3 class="hint">Repères</h3>
          <For each={marks}>
            {(note) => (
              <div class="rail-card">
                <div class="rail-kind">
                  <span>{kind(note.tag)}</span>
                  <Citation atMs={note.timestamp_ms} kind="note" onSeek={nothing} />
                </div>
                <span>{note.content_md}</span>
              </div>
            )}
          </For>
        </aside>
      </div>
    </section>
  );
}
