import { Button } from "@ui-sdk/solid/button";
import type { JSX } from "@solidjs/web";
import { For, Show } from "solid-js";
import type { ProposalSpec } from ".";
import { GROUPS } from "./data";
import { ART, type ArtName } from "./p13-art";
import { Win } from "./parts";
import "./p13-empty.css";

const LATEST = GROUPS[0]!.rows[0]!.label;

interface State {
  art: ArtName;
  title?: string;
  text: string;
  action?: string;
  /** The small line the first opening already has under its button. */
  hint?: string;
  /** The same words in the English app: title, sentence, button. */
  en: string[];
}

const HOME: State = {
  art: "home",
  text: "Reprenez la dernière réunion, ou choisissez-en une dans la liste.",
  action: `Ouvrir « ${LATEST} »`,
  en: ["Pick up your latest meeting, or choose one from the list.", "Open “{title}”"],
};

const FAMILY: [string, State][] = [
  ["Accueil avec des réunions", HOME],
  [
    "Première ouverture (texte actuel)",
    {
      art: "first",
      title: "Votre première réunion",
      text: "Votre micro et le son de l'appel sont enregistrés séparément.",
      action: "Enregistrer",
      hint: "Aucun bot ne rejoint l'appel. Raccourci : ⌥⌘R.",
      en: ["Your first meeting", "Your microphone and the call's sound are recorded separately.", "Record"],
    },
  ],
  [
    "Recherche sans résultat",
    {
      art: "search",
      title: "Aucune réunion trouvée",
      text: "Essayez un autre mot : la recherche lit les titres, les transcriptions et vos notes.",
      action: "Effacer la recherche",
      en: ["No meetings found", "Try another word: search reads titles, transcripts and your notes.", "Clear search"],
    },
  ],
  [
    "Transcription sans parole",
    {
      art: "speech",
      title: "Aucune parole détectée",
      text: "Vérifiez le micro choisi, puis lancez le test audio dans les Réglages.",
      action: "Ouvrir les Réglages",
      en: ["No speech detected", "Check the selected microphone, then run the audio test in Settings.", "Open Settings"],
    },
  ],
  [
    "Sans compte rendu (dessiné, texte seul conseillé)",
    {
      art: "summary",
      title: "Pas de compte rendu",
      text: "Configurez un fournisseur d'IA dans les Réglages pour en générer un.",
      action: "Ouvrir les Réglages",
      en: ["No summary", "Set up an AI provider in Settings to generate one.", "Open Settings"],
    },
  ],
  [
    "Aucune action (onglet et page)",
    {
      art: "actions",
      title: "Aucune action à valider",
      text: "Seul un assistant IA connecté peut en proposer : le compte rendu n'en crée pas.",
      en: ["No actions to review", "Only a connected AI assistant can propose one: the summary never does."],
    },
  ],
];

const DIRECTIONS: [string, ArtName][] = [
  ["1. La réunion devient des notes (conseillée)", "home"],
  ["2. Les objets de l'application", "objects"],
  ["3. Les barres du logo, couchées", "bars"],
];

/** Where an empty place stays words only, and why. */
const PLAIN = [
  ["Liste des réunions vide ou sans résultat", "Colonne étroite : une phrase suffit, le dessin est dans la page."],
  ["Compte rendu absent", "Une partie d'une page qui porte vos notes : un dessin les repousserait."],
  ["Compte rendu ou transcription pendant l'appel", "Une attente, pas un vide ; un dessin suggérerait une écoute en direct."],
  ["Transcription ou compte rendu en cours", "Chargement : la progression est déjà là."],
  ["Échec, enregistrement interrompu, liste illisible", "Erreurs : la cause et le bouton pour réessayer."],
  ["Vos notes, moments", "L'éditeur invite à écrire ; sans moment, la liste disparaît."],
  ["Lecteur sans audio", "Une ligne dans la barre de lecture."],
  ["Recherche dans la transcription, « Rien de relevé »", "Une ligne au milieu d'un contenu."],
  ["Export sans transcription", "Une ligne sous l'option, dans la fenêtre d'export."],
  ["Menu de la barre des menus, Réglages", "Aucune liste vide : toujours un état et un bouton."],
];

/** One empty place: drawing, title, one sentence, one button. Never the black one: Enregistrer keeps it. */
function EmptyState(props: { state: State; solid?: boolean }) {
  const Drawing = () => ART[props.state.art]();
  return (
    <div class="ev-state">
      <Drawing />
      <Show when={props.state.title}>{(title) => <h3>{title()}</h3>}</Show>
      <p>{props.state.text}</p>
      <Show when={props.state.action}>
        {(label) => (
          <Button data-variant={props.solid ? "solid" : undefined} title={label()}>
            <Show when={props.solid}>
              <span class="rec-dot" aria-hidden="true" />
            </Show>
            <span class="ev-label">{label()}</span>
          </Button>
        )}
      </Show>
      <Show when={props.state.hint}>{(hint) => <p class="prop-hint">{hint()}</p>}</Show>
    </div>
  );
}

const Home = (props: { width: number; children: JSX.Element }) => (
  <Win width={props.width} height={720} selected={null} label="Accueil">
    {props.children}
  </Win>
);

const Body = () => (
  <div class="prop-empty">
    <For each={[1100, 900]}>
      {(width) => (
        <div class="prop-case">
          <h4>Accueil, {width} × 720</h4>
          <div class="prop-side">
            <span class="prop-tag">Avant</span>
            <div data-shot={`before-${width}`}>
              <div inert>
                <Home width={width}>
                  <p class="empty">Sélectionnez une réunion</p>
                </Home>
              </div>
            </div>
          </div>
          <div class="prop-side">
            <span class="prop-tag" data-after="">
              Après
            </span>
            <div data-shot={`after-${width}`}>
              <Home width={width}>
                <EmptyState state={HOME} />
              </Home>
            </div>
          </div>
        </div>
      )}
    </For>
    <div class="prop-case">
      <h4>Trois directions</h4>
      <div class="ev-grid">
        <For each={DIRECTIONS}>
          {([name, art]) => (
            <section class="ev-card" data-direction={art}>
              <h5>{name}</h5>
              <EmptyState state={{ ...HOME, art }} />
            </section>
          )}
        </For>
      </div>
    </div>
    <div class="prop-case">
      <h4>La famille, direction 1</h4>
      <div class="ev-grid" data-shot="family">
        <For each={FAMILY}>
          {([name, state]) => (
            <section class="ev-card">
              <h5>{name}</h5>
              <EmptyState state={state} solid={state.art === "first"} />
            </section>
          )}
        </For>
      </div>
    </div>
    <div class="prop-case">
      <h4>Textes anglais</h4>
      <table class="ev-plain">
        <tbody>
          <For each={FAMILY}>
            {([name, state]) => (
              <tr>
                <th scope="row">{name}</th>
                <td>{state.en.join(" · ")}</td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </div>
    <div class="prop-case">
      <h4>Ce qui reste en texte</h4>
      <table class="ev-plain">
        <tbody>
          <For each={PLAIN}>
            {([place, why]) => (
              <tr>
                <th scope="row">{place}</th>
                <td>{why}</td>
              </tr>
            )}
          </For>
        </tbody>
      </table>
    </div>
  </div>
);

export const emptyStates: ProposalSpec = {
  id: "empty-states",
  title: "Les écrans vides",
  why: "Une page vide dit ce qu'elle attend et propose le pas suivant, avec un dessin discret. Les petites places restent en texte.",
  covers: ["état vide", "illustrations", "accueil"],
  Body,
};
