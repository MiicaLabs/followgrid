import { For, Show } from "solid-js";
import { Summary } from "../../main/Summary";
import type { ProposalSpec } from ".";
import { MEETING, PEOPLE, READY, SUMMARY } from "./data";
import { MeetingPage, Pair, Win } from "./parts";
import { MeetingHead } from "./speakers";
import "./meeting-header-proposal.css";

const nothing = () => undefined;

const CASES = [
  { label: "Fenêtre de 1280 px, barre latérale ouverte", width: 1280, collapsed: false },
  { label: "Fenêtre de 1280 px, barre latérale masquée", width: 1280, collapsed: true },
  { label: "Fenêtre de 900 px, barre latérale ouverte", width: 900, collapsed: false },
  { label: "Fenêtre de 900 px, barre latérale masquée", width: 900, collapsed: true },
];

/** The top of the main window. */
function TopOfWindow(props: { width: number; collapsed: boolean; proposed?: boolean }) {
  return (
    <Win width={props.width} collapsed={props.collapsed} proposed={props.proposed} label="Haut de la fenêtre principale">
      <MeetingPage>
        <Show
          when={props.proposed}
          fallback={
            <header class="meeting-head">
              <div class="meeting-title">
                <p class="meeting-meta">{MEETING.meta}</p>
                <div class="title-row">
                  <h1>{MEETING.title}</h1>
                </div>
                <p class="meeting-legend">
                  <span data-source="mic">Vous</span>
                  <span data-source="system">Les autres</span>
                </p>
              </div>
            </header>
          }
        >
          <MeetingHead title={MEETING.title} meta={MEETING.meta} people={PEOPLE} />
        </Show>
        <Summary summary={SUMMARY} meeting={READY} settings={null} onSeek={nothing} onOpenSettings={nothing} onSummarize={nothing} />
      </MeetingPage>
    </Win>
  );
}

export const header: ProposalSpec = {
  id: "prop-header",
  title: "En-tête et onglets",
  why: "Le logo et le nom montent à côté des boutons de fenêtre : boutons, logo, recherche et barre latérale tiennent sur une seule ligne. Les onglets prennent la piste grise des Réglages.",
  covers: ["O2", "O3", "O6", "F17 (compteur)"],
  Body: () => (
    <>
      <p class="prop-hint">
        Les trois pastilles en haut à gauche simulent les boutons de fenêtre du Mac. À 900 px, la barre latérale passe de
        232 à 272 px pour que la ligne tienne.
      </p>
      <For each={CASES}>
        {(size) => (
          <Pair
            label={size.label}
            stack
            before={<TopOfWindow width={size.width} collapsed={size.collapsed} />}
            after={<TopOfWindow width={size.width} collapsed={size.collapsed} proposed />}
          />
        )}
      </For>
    </>
  ),
};
