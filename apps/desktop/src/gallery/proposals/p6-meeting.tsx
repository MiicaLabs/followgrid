import { Button } from "@ui-sdk/solid/button";
import type { MeetingDto, MeetingSummaryDto, SummaryItemDto } from "@followgrid/protocol-ts";
import { For, Show } from "solid-js";
import { Icon } from "../../components/Icon";
import { ActionBanner, ActionCards } from "../../main/ActionCards";
import { Citation } from "../../main/Citation";
import { PlayerBar } from "../../main/PlayerBar";
import { Summary } from "../../main/Summary";
import { Transcript } from "../../main/Transcript";
import { talkShare } from "../../main/transcriptView";
import type { ProposalSpec } from ".";
import { CARDS, MEETING, NOTES, READY, SEGMENTS, SUMMARY } from "./data";
import { MeetingPage, Notes, OldNotes, Pair, VoiceLine, Win } from "./parts";
import "./p6-meeting.css";

const nothing = () => undefined;
const DURATION = 2_520_000;

const DONE = { status: "ready", voices_mixed: false, transcript_engine: "local" } as MeetingDto;

const item = (text: string, at: number, noted = false): SummaryItemDto => ({
  text,
  noted,
  citations: [{ kind: "segment", at_ms: at }],
});

const PAGE: MeetingSummaryDto = {
  ...SUMMARY,
  decisions: [item("La livraison reste le 14 décembre.", 252_000, true), item("Le périmètre est figé vendredi.", 580_000)],
  open_questions: [item("L'export PDF sera-t-il prêt pour la démonstration ?", 1_052_000)],
};

const Player = () => (
  <PlayerBar
    os="macos"
    playable
    playing={false}
    playedMs={252_000}
    durationMs={DURATION}
    rate={1}
    onToggle={nothing}
    onBack={nothing}
    onRate={nothing}
    onSeek={nothing}
  />
);

const transcript = () => (
  <Transcript
    segments={SEGMENTS}
    notes={NOTES}
    active={1}
    playing={false}
    playedMs={252_000}
    durationMs={DURATION}
    meeting={DONE}
    onSeek={nothing}
    onOpenSettings={nothing}
    onTranscribe={nothing}
  />
);

/** The page as it is today. */
function Before(props: { width: number; tab: "notes" | "transcription" }) {
  return (
    <Win width={props.width} height={980} label="Page de réunion actuelle">
      <MeetingPage tab={props.tab}>
        <header class="meeting-head">
          <div class="meeting-title">
            <p class="meeting-meta">{MEETING.meta}</p>
            <div class="title-row">
              <h1>{MEETING.title}</h1>
              <button type="button" class="icon-button" aria-label="Renommer la réunion">
                <Icon name="pencil" />
              </button>
            </div>
            <p class="meeting-legend">
              <span data-source="mic">Vous</span>
              <span data-source="system">Les autres</span>
              <span class="badge">
                <Icon name="lock" size={12} />
                Capturé localement
              </span>
            </p>
          </div>
        </header>
        <Show when={props.tab === "notes"} fallback={transcript()}>
          <ActionBanner cards={CARDS} onOpen={nothing} />
          <div class="notes-layout">
            <div class="column">
              <Summary summary={PAGE} meeting={READY} settings={null} onSeek={nothing} onOpenSettings={nothing} onSummarize={nothing} />
              <OldNotes notes={NOTES} />
            </div>
            <ActionCards cards={CARDS} onCard={nothing} />
          </div>
        </Show>
      </MeetingPage>
      <Player />
    </Win>
  );
}

function Section(props: { title: string; items: SummaryItemDto[] }) {
  return (
    <section class="prop-part">
      <h3>{props.title}</h3>
      <ul>
        <For each={props.items}>
          {(entry) => (
            <li>
              <span class="prop-part-text">{entry.text}</span>
              <Show when={entry.noted}>
                <span class="badge" data-tone="human">
                  Noté par vous
                </span>
              </Show>
              <For each={entry.citations}>{(cite) => <Citation atMs={cite.at_ms} kind={cite.kind} onSeek={nothing} />}</For>
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}

/** The same header on both tabs: title, share of each voice and the line of who spoke when. */
const Head = () => (
  <header class="prop-head">
    <p class="meeting-meta">{MEETING.meta}</p>
    <div class="title-row">
      <h1>{MEETING.title}</h1>
      <button type="button" class="icon-button" aria-label="Renommer la réunion">
        <Icon name="pencil" />
      </button>
    </div>
    <p class="meeting-legend">
      <span data-source="mic">Vous · {talkShare(SEGMENTS).mic} %</span>
      <span data-source="system">Les autres · {talkShare(SEGMENTS).system} %</span>
      <span class="prop-local">
        <Icon name="lock" size={12} />
        Capturé localement
      </span>
    </p>
    <button
      type="button"
      class="prop-seek"
      aria-label={`Qui a parlé quand : vous ${talkShare(SEGMENTS).mic} %, les autres ${talkShare(SEGMENTS).system} %. Cliquez pour vous y rendre`}
    >
      <VoiceLine segments={SEGMENTS} totalMs={DURATION} />
    </button>
  </header>
);

/** The proposed page: one column of 640 px, parted by space. */
function After(props: { width: number; tab: "notes" | "transcription" }) {
  return (
    <Win
      width={props.width}
      height={props.tab === "notes" ? 1080 : 900}
      proposed
      class="prop-editorial"
      label="Page de réunion proposée"
    >
      <MeetingPage tab={props.tab}>
        <Head />
        <Show when={props.tab === "notes"} fallback={transcript()}>
          <section class="banner prop-todo" aria-label="Propositions à valider">
            <Icon name="square-check" />
            <p>
              <strong>2 actions à valider</strong>
              <span>Un e-mail et une tâche, préparés par l'IA</span>
            </p>
            <Button data-size="sm">Voir</Button>
          </section>
          <section class="prop-summary" aria-label="Compte rendu">
            <div class="prop-section-head">
              <h2>Compte rendu</h2>
              <span class="badge">
                <Icon name="sparkles" size={12} />
                Généré par IA
              </span>
              <button type="button" class="icon-button" aria-label="Actions du compte rendu">
                <Icon name="ellipsis" />
              </button>
            </div>
            <p class="prop-overview">{PAGE.overview}</p>
            <Section title="Décisions" items={PAGE.decisions} />
            <Section title="Prochaines étapes" items={PAGE.action_items} />
            <Section title="Questions ouvertes" items={PAGE.open_questions} />
          </section>
          <Notes notes={NOTES} />
        </Show>
      </MeetingPage>
      <Player />
    </Win>
  );
}

const CASES = [
  { label: "Notes, fenêtre de 1280 px", width: 1280, tab: "notes" },
  { label: "Notes, fenêtre de 900 px", width: 900, tab: "notes" },
  { label: "Transcription, fenêtre de 1280 px : la même colonne et le même en-tête", width: 1280, tab: "transcription" },
  { label: "Transcription, fenêtre de 900 px", width: 900, tab: "transcription" },
] as const;

export const meeting: ProposalSpec = {
  id: "p6-reunion",
  title: "La page d'une réunion",
  why: "Une page qui se lit comme un document : une seule colonne, de l'air à la place des cartes, et sous le titre la ligne des deux voix, qui montre qui a parlé quand. Les deux onglets partagent cet en-tête.",
  covers: ["S1", "S2", "F9 (Prochaines étapes, à valider)", "F13", "F14", "F16", "N9a"],
  Body: () => (
    <>
      <p class="prop-hint">
        Deux choix à valider : le rail des actions devient un bandeau, et dans la transcription le rail « Repères »
        disparaît (vos repères restent sous les phrases et dans l'onglet Notes). La frise « qui a parlé quand » devient la
        ligne de l'en-tête, cliquable comme aujourd'hui. Les données sont des exemples.
      </p>
      <For each={CASES}>
        {(shown) => (
          <Pair
            label={shown.label}
            stack
            before={<Before width={shown.width} tab={shown.tab} />}
            after={<After width={shown.width} tab={shown.tab} />}
          />
        )}
      </For>
    </>
  ),
};
