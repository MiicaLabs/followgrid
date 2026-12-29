import { Button } from "@ui-sdk/solid/button";
import type { ActionCardDto } from "@followgrid/protocol-ts";
import type { JSX } from "@solidjs/web";
import { For, Show } from "solid-js";
import { ActionCardView } from "../../components/ActionCardView";
import { Icon } from "../../components/Icon";
import { ActionList } from "../../main/ActionCards";
import type { ProposalSpec } from ".";
import { CARDS, GROUPS, MEETING } from "./data";
import { Pair, VoiceLine, Win } from "./parts";
import "./p8-first.css";

const nothing = () => undefined;

/** The two voices at rest, on an empty screen. */
const Rest = () => (
  <>
    <VoiceLine />
    <p class="meeting-legend">
      <span data-source="mic">Vous</span>
      <span data-source="system">Les autres</span>
    </p>
  </>
);

/** A window with no meeting yet. */
function FirstRun(props: { width: number; proposed?: boolean }) {
  return (
    <Win
      width={props.width}
      height={620}
      proposed={props.proposed}
      class="prop-first"
      label={props.proposed ? "Première ouverture proposée" : "Première ouverture actuelle"}
      groups={[]}
      selected={null}
      waiting={0}
    >
      <Show when={props.proposed} fallback={<p class="empty">Sélectionnez une réunion</p>}>
        <div class="prop-welcome">
          <Rest />
          <h1>Votre première réunion</h1>
          <p>Vous (bleu) et Les autres (orange) sont transcrits séparément.</p>
          <Button data-variant="solid" data-size="lg">
            <span class="rec-dot" aria-hidden="true" />
            Enregistrer
          </Button>
          <p class="prop-hint">Aucun bot ne rejoint l'appel. Raccourci : ⌥⌘R.</p>
        </div>
      </Show>
    </Win>
  );
}

const APPROVE: Record<string, string> = { c1: "Valider l'e-mail", c2: "Valider la tâche" };

const Proposal = (props: { card: ActionCardDto }) => (
  <ActionCardView
    card={props.card}
    actions={
      <>
        <Button data-variant="solid">{APPROVE[props.card.id]}</Button>
        <Button data-variant="ghost">Écarter</Button>
      </>
    }
  />
);

type Queue = "waiting" | "approved" | "done";

/** The "Actions à valider" page: everything waiting, one approved, or all handled. */
function Actions(props: { width: number; height: number; state: Queue; proposed?: boolean }) {
  const cards = () => (props.state === "waiting" ? CARDS : props.state === "approved" ? CARDS.slice(1) : []);
  const group = (list: JSX.Element) => (
    <div class="queue-group">
      <div class="queue-head">
        <h2>{MEETING.title}</h2>
        <Button data-size="sm">Ouvrir la réunion</Button>
      </div>
      {list}
    </div>
  );
  // The meeting's row counts what is still waiting.
  const groups = () => {
    const left = cards().length;
    const detail = left > 0 ? `42 min · ${left} action${left > 1 ? "s" : ""} à valider` : "42 min";
    const [today, ...rest] = GROUPS;
    return [{ ...today!, rows: [{ ...today!.rows[0]!, detail }] }, ...rest];
  };
  return (
    <Win
      width={props.width}
      height={props.height}
      groups={groups()}
      proposed={props.proposed}
      class="prop-queue"
      label={props.proposed ? "Page des actions proposée" : "Page des actions actuelle"}
      selected={null}
      waiting={cards().length}
    >
      <section class="actions queue" aria-label="Actions à valider">
        <Show when={!props.proposed || props.state !== "done"}>
          <h1>Actions à valider</h1>
        </Show>
        <Show
          when={props.proposed}
          fallback={
            <Show when={cards().length > 0} fallback={<p class="empty">Aucune action à valider.</p>}>
              {group(<ActionList cards={cards()} onCard={nothing} />)}
            </Show>
          }
        >
          <Show
            when={props.state !== "done"}
            fallback={
              <div class="prop-welcome">
                <Rest />
                <h1>Tout est traité</h1>
                <p>Les prochaines propositions à valider apparaîtront ici après une réunion.</p>
              </div>
            }
          >
            <p class="prop-hint">Préparées par l'IA. Chaque texte est affiché en entier, à relire avant de décider.</p>
            {group(
              <ul>
                <Show when={props.state === "approved"}>
                  <li class="prop-receipt" role="status">
                    <Icon name="check" />
                    <span>E-mail pour Claire Dubois</span>
                    <time>Validée à 14:32</time>
                  </li>
                </Show>
                <For each={cards()}>{(card) => <Proposal card={card} />}</For>
              </ul>,
            )}
          </Show>
        </Show>
      </section>
    </Win>
  );
}

const CASES: { label: string; width: number; height: number; state: Queue }[] = [
  { label: "Actions à valider, tout le texte, fenêtre de 1280 px", width: 1280, height: 940, state: "waiting" },
  { label: "Actions à valider, fenêtre de 900 px", width: 900, height: 980, state: "waiting" },
  { label: "Après une validation : la carte devient une ligne (avant, elle disparaît)", width: 1280, height: 640, state: "approved" },
  { label: "Quand tout est traité, fenêtre de 900 px", width: 900, height: 560, state: "done" },
];

export const first: ProposalSpec = {
  id: "p8-premiere-fois",
  title: "Première ouverture et actions à valider",
  why: "La fenêtre vide dit quoi faire avec un seul bouton. Les propositions de l'IA se lisent en entier, leur bouton dit ce qu'on valide, et chaque décision laisse une trace.",
  covers: ["F3", "F4", "N5", "S1", "S5", "F9 (Enregistrer, à valider)"],
  Body: () => (
    <>
      <p class="prop-hint">
        Valider met seulement la proposition en file d'attente : aujourd'hui l'application n'envoie aucun e-mail et ne
        crée aucune tâche. Les boutons ne le promettent donc pas. L'animation de la ligne est au bloc 5.
      </p>
      <For each={[1280, 900]}>
        {(width) => (
          <Pair
            label={`Première ouverture, fenêtre de ${width} px`}
            stack
            before={<FirstRun width={width} />}
            after={<FirstRun width={width} proposed />}
          />
        )}
      </For>
      <For each={CASES}>
        {(shown) => (
          <Pair label={shown.label} stack before={<Actions {...shown} />} after={<Actions {...shown} proposed />} />
        )}
      </For>
    </>
  ),
};
