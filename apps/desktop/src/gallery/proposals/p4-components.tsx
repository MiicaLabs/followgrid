import { Button } from "@ui-sdk/solid/button";
import { Field, FieldError, FieldLabel } from "@ui-sdk/solid/field";
import { Input } from "@ui-sdk/solid/input";
import { Radio, RadioGroup, RadioIndicator } from "@ui-sdk/solid/radio";
import { Switch, SwitchThumb } from "@ui-sdk/solid/switch";
import type { JSX } from "@solidjs/web";
import type { ActionCardDto, ActionStateDto } from "@followgrid/protocol-ts";
import { For, Show } from "solid-js";
import { ActionCardView } from "../../components/ActionCardView";
import { Icon } from "../../components/Icon";
import { StatePill } from "../../components/StatePill";
import type { ProposalSpec } from ".";
import { Pair } from "./parts";
import "./p4-components.css";

const VARIANTS = [
  ["Principal", "solid", "Enregistrer"],
  ["Secondaire", undefined, "Exporter"],
  ["Discret", "ghost", "Annuler"],
  ["Suppression", "destructive", "Supprimer"],
] as const;
const STATES = ["Repos", "Survol", "Focus", "Désactivé", "Chargement"] as const;

/** Every variant in every state, one table per height. */
function Buttons(props: { heights: [size: "sm" | "lg" | undefined, px: number][] }) {
  return (
    <div class="prop-scroll" tabindex="0" role="group" aria-label="Tableau des boutons">
      <For each={props.heights}>
        {([size, px]) => (
          <table class="prop-table">
            <caption>Hauteur {px}</caption>
            <thead>
              <tr>
                <td />
                <For each={STATES}>{(state) => <th scope="col">{state}</th>}</For>
              </tr>
            </thead>
            <tbody>
              <For each={VARIANTS}>
                {([name, variant, label]) => (
                  <tr>
                    <th scope="row">{name}</th>
                    <For each={STATES}>
                      {(state) => (
                        <td>
                          <Button
                            data-variant={variant}
                            data-size={size}
                            data-g-state={state}
                            disabled={state === "Désactivé"}
                            data-pending={state === "Chargement" ? "" : undefined}
                            aria-busy={state === "Chargement" ? "true" : undefined}
                          >
                            {label}
                          </Button>
                        </td>
                      )}
                    </For>
                  </tr>
                )}
              </For>
            </tbody>
          </table>
        )}
      </For>
    </div>
  );
}

const TOGGLES = [
  ["Repos", undefined, false],
  ["Focus", "Focus", false],
  ["Désactivé", undefined, true],
] as const;

function Toggles() {
  return (
    <table class="prop-table">
      <caption class="prop-visually-hidden">Interrupteurs et boutons radio</caption>
      <thead>
        <tr>
          <td />
          <th scope="col">Éteint</th>
          <th scope="col">Allumé</th>
          <th scope="col">Non choisi</th>
          <th scope="col">Choisi</th>
        </tr>
      </thead>
      <tbody>
        <For each={TOGGLES}>
          {([name, forced, disabled]) => (
            <tr>
              <th scope="row">{name}</th>
              <For each={[false, true]}>
                {(on) => (
                  <td>
                    <Switch defaultChecked={on} disabled={disabled} data-g-state={forced} aria-label={`${name}, ${on ? "allumé" : "éteint"}`}>
                      <SwitchThumb />
                    </Switch>
                  </td>
                )}
              </For>
              <For each={[false, true]}>
                {(on) => (
                  <td>
                    <RadioGroup defaultValue={on ? "a" : ""} disabled={disabled} aria-label={`${name}, ${on ? "choisi" : "non choisi"}`}>
                      <Radio value="a" data-g-state={forced} aria-label="Option">
                        <RadioIndicator />
                      </Radio>
                    </RadioGroup>
                  </td>
                )}
              </For>
            </tr>
          )}
        </For>
      </tbody>
    </table>
  );
}

function Fields() {
  return (
    <div class="prop-stack">
      <Field>
        <FieldLabel>Au repos</FieldLabel>
        <Input defaultValue="Point projet" />
      </Field>
      <Field>
        <FieldLabel>Avec le focus</FieldLabel>
        <Input defaultValue="Point projet" data-g-state="Focus" />
      </Field>
      <Field invalid>
        <FieldLabel>Invalide</FieldLabel>
        <Input defaultValue="http://exemple.test" />
        <FieldError>
          <Icon name="circle-alert" size={14} />
          L'adresse doit commencer par https://
        </FieldError>
      </Field>
      <Field>
        <FieldLabel>Désactivé</FieldLabel>
        <Input disabled defaultValue="Point projet" />
      </Field>
    </div>
  );
}

/** Focus on a button, a black one, an icon button, a field, a switch and a dark surface. */
function Focused() {
  return (
    <div class="prop-row">
      <Button data-g-state="Focus">Exporter</Button>
      <Button data-variant="solid" data-g-state="Focus">
        Enregistrer
      </Button>
      <button type="button" class="icon-button" data-g-state="Focus" aria-label="Autres actions">
        <Icon name="ellipsis" />
      </button>
      <Input class="prop-short" defaultValue="Rechercher" data-g-state="Focus" aria-label="Exemple de champ" />
      <Switch data-g-state="Focus" aria-label="Exemple d'interrupteur">
        <SwitchThumb />
      </Switch>
      <span class="prop-dark">
        <button type="button" data-g-state="Focus">
          Afficher
        </button>
      </span>
    </div>
  );
}

const LIFECYCLE: ActionStateDto[] = ["draft", "pending_review", "approved", "executed", "rejected", "failed"];

function Badges(props: { proposed?: boolean }) {
  return (
    <div class="prop-stack">
      <div class="prop-row">
        <For each={LIFECYCLE}>{(state) => <StatePill state={state} />}</For>
      </div>
      <div class="prop-row">
        <span class="badge" data-tone="human">
          <Icon name="pencil" size={12} />
          Noté par vous
        </span>
        <span class="badge">
          <Icon name="lock" size={12} />
          Capturé localement
        </span>
      </div>
      <div class="prop-counts">
        <p>
          <span>Actions à valider</span>
          <span class={props.proposed ? "prop-count" : "kbd"}>2</span>
        </p>
        <p>
          <span>Réglages</span>
          <kbd class="kbd">⌘,</kbd>
        </p>
      </div>
    </div>
  );
}

const CARD: ActionCardDto = {
  id: "prop-card",
  meeting_id: "m3",
  kind: "gmail_draft",
  state: "pending_review",
  title: "Envoyer le récapitulatif au client",
  payload_json: JSON.stringify({
    to: "Claire Dubois · Atelier Nord",
    subject: "Suite à notre point du 5 décembre",
    body: "Bonjour Claire, merci pour votre temps. Comme convenu : la livraison reste fixée au 14 décembre et le périmètre est figé vendredi. Je vous montre l'export des notes le 12. Si un point vous semble manquer, répondez-moi avant jeudi. Bien à vous, Marc",
  }),
  source_quote: null,
  last_error: null,
};

function Cards(props: { approve: string }) {
  return (
    <div class="prop-stack">
      <ul class="prop-list">
        <ActionCardView
          card={CARD}
          actions={
            <>
              <Button data-variant="solid">{props.approve}</Button>
              <Button data-variant="ghost">Écarter</Button>
            </>
          }
        />
      </ul>
      <div class="surface">Carte de compte rendu</div>
      <div class="banner">Carte d'état : la génération a échoué, vos notes sont intactes.</div>
    </div>
  );
}

function TitlesBefore() {
  return (
    <div class="prop-stack">
      <div class="settings-step">
        <h2 class="prop-old-title">Conservation de l'audio</h2>
        <p class="hint">Aide des réglages, en 12 px.</p>
      </div>
      <div class="notes-head">
        <h2>Vos notes</h2>
        <span class="hint">Aide des notes, en 13 px.</span>
      </div>
      <div class="summary-section">
        <h3>Décisions</h3>
        <p class="prop-legend" data-square="">
          <span data-source="mic">Ma voix</span>
          <span data-source="system">Audio système</span>
        </p>
      </div>
    </div>
  );
}

function TitlesAfter() {
  return (
    <div class="prop-stack">
      <For each={[["Conservation de l'audio", "S'applique aux prochaines réunions."], ["Vos notes", "Jamais réécrites par l'IA."]]}>
        {([title, hint]) => (
          <div>
            <p class="prop-title">{title}</p>
            <p class="prop-hint">{hint}</p>
          </div>
        )}
      </For>
      <div class="prop-stack">
        <p class="prop-subtitle">Décisions</p>
        <p class="prop-legend">
          <span data-source="mic">Votre micro</span>
          <span data-source="system">Son de l'appel</span>
        </p>
      </div>
    </div>
  );
}

function Group(props: { label: string; note?: string; stack?: boolean; before: JSX.Element; after: JSX.Element }) {
  return (
    <div class="prop-old-controls">
      <Pair label={props.label} stack={props.stack} before={props.before} after={props.after} />
      <Show when={props.note}>{(note) => <p class="prop-hint">{note()}</p>}</Show>
    </div>
  );
}

export const components: ProposalSpec = {
  id: "p4-composants",
  title: "Un seul style par composant",
  why: "Des boutons en pilule en trois hauteurs, une seule carte, un seul champ et un focus bien visible, pour que rien ne se ressemble à tort.",
  covers: ["O5", "F3 (libellé et texte complet)", "F10", "F11", "F12", "F13", "F17"],
  Body: () => (
    <>
      <Group
        label="Boutons : toutes les variantes et tous les états"
        note="Les états désactivés gardent les gris du design system ; ils sont hors de la règle de contraste."
        stack
        before={<Buttons heights={[["sm", 28], [undefined, 36], ["lg", 48]]} />}
        after={<Buttons heights={[["sm", 28], [undefined, 32], ["lg", 40]]} />}
      />
      <Group
        label="Focus : une seule ligne"
        note="Sur un contrôle à bordure, la bordure devient un trait encre de 2 px, sans écart ni décalage. Sans bordure, un seul trait. Autour d'un bouton noir le trait est gris, autour d'un rouge il est noir, sur fond sombre il est blanc. Essayez avec la touche Tabulation."
        before={<Focused />}
        after={<Focused />}
      />
      <Group
        label="Interrupteurs et boutons radio"
        note="Avant, un interrupteur désactivé allumé ressemblait à un éteint. Après, la piste éteinte est plus foncée et l'allumé désactivé reste à l'encre, à 40 %."
        before={<Toggles />}
        after={<Toggles />}
      />
      <Group label="Champs" before={<Fields />} after={<Fields />} />
      <Group label="Étiquettes et compteur" before={<Badges />} after={<Badges proposed />} />
      <Group
        label="Cartes"
        note="Valider ne fait que mettre la carte en file : le libellé ne promet ni envoi ni création."
        before={<Cards approve="Valider…" />}
        after={<Cards approve="Valider l'e-mail" />}
      />
      <Group label="Titres de section, aide et légende" before={<TitlesBefore />} after={<TitlesAfter />} />
    </>
  ),
};
