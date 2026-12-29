import { Button } from "@ui-sdk/solid/button";
import type { MeetingDto, MeetingSummaryDto, SummaryItemDto } from "@followgrid/protocol-ts";
import { createSignal, For, Show, untrack } from "solid-js";
import { Icon } from "../../components/Icon";
import { ActionBanner, ActionCards } from "../../main/ActionCards";
import { Citation } from "../../main/Citation";
import { PlayerBar } from "../../main/PlayerBar";
import { Summary } from "../../main/Summary";
import { Transcript } from "../../main/Transcript";
import type { ProposalSpec } from ".";
import { CARDS, DURATION, MEETING, NOTES, PEOPLE, READY, SEGMENTS, SUMMARY } from "./data";
import { MeetingPage, Notes, OldNotes, Pair, Win } from "./parts";
import { MeetingHead, renamed, Turns, UnknownPeople } from "./speakers";
import "./p6-meeting.css";

const nothing = () => undefined;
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

/** The proposed page: one column of 640 px, parted by space. */
function After(props: { width: number; tab: "notes" | "transcription" }) {
  const [names, setNames] = createSignal(PEOPLE);
  return (
    <Win
      width={props.width}
      height={props.tab === "notes" ? 1080 : 900}
      proposed
      class="prop-editorial"
      label="Page de réunion proposée"
    >
      <MeetingPage tab={props.tab}>
        <MeetingHead title={MEETING.title} meta={MEETING.meta} people={names()} />
        <Show
          when={props.tab === "notes"}
          fallback={<Turns names={names()} onRename={(person, name) => setNames((old) => renamed(old, person, name))} />}
        >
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

/** One state of the rename, on the first two turns. */
function Rename(props: { label: string; names: string[]; open?: number }) {
  const [names, setNames] = createSignal(untrack(() => props.names));
  return (
    <figure>
      <figcaption>{props.label}</figcaption>
      <Turns
        lines={[0, 1]}
        names={names()}
        open={props.open}
        onRename={(person, name) => setNames((old) => renamed(old, person, name))}
      />
    </figure>
  );
}

export const meeting: ProposalSpec = {
  id: "p6-reunion",
  title: "La page d'une réunion",
  why: "Une page qui se lit comme un document : une seule colonne, de l'air à la place des cartes, et sous le titre une ligne fine par personne, qui montre combien elles étaient et qui a parlé quand. La transcription nomme chaque intervention, et un nom se change d'un clic.",
  covers: ["S1", "S2", "F9 (Prochaines étapes, à valider)", "F13", "F14", "F16", "N9a"],
  Body: () => (
    <>
      <p>
        Reconnaître les personnes n'existe pas encore : aujourd'hui l'application sépare seulement votre micro et le son de
        l'appel. Ce serait un nouveau travail, fait après l'appel.
      </p>
      <p class="prop-hint">
        Deux choix à valider : le rail des actions devient un bandeau, et dans la transcription le rail « Repères »
        disparaît (vos repères restent sous les phrases et dans l'onglet Notes). La frise « qui a parlé quand » monte dans
        l'en-tête, cliquable comme aujourd'hui. Bleu : votre voix ; orange : les personnes entendues dans l'appel, qu'on
        distingue par leur ligne et leur nom. Les données sont des exemples.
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
      <div class="prop-case">
        <h4>Nommer une personne : un clic sur son nom, et il change dans toute la réunion</h4>
        <div class="prop-after prop-states">
          <Rename label="Avant de renommer" names={PEOPLE} />
          <Rename label="Le champ ouvert" names={PEOPLE} open={0} />
          <Rename label="Après" names={renamed(PEOPLE, 1, "Claire Dubois")} />
        </div>
      </div>
      <div class="prop-case">
        <h4>Quand les personnes ne peuvent pas être distinguées : ni nombre ni nom inventés</h4>
        <div class="prop-after prop-states">
          <figure>
            <UnknownPeople />
            <Turns lines={[0, 1, 2]} names={PEOPLE} unknown />
          </figure>
        </div>
      </div>
    </>
  ),
};
