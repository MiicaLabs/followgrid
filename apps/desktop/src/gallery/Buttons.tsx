import { Button } from "@ui-sdk/solid/button";
import { For } from "solid-js";
import type { ActionStateDto } from "@followgrid/protocol-ts";
import { Icon } from "../components/Icon";
import { StatePill } from "../components/StatePill";
import { Section, Specimen } from "./Section";

const BUTTON_TYPES = [
  ["Primaire", "solid"],
  ["Secondaire", undefined],
  ["Fantôme", "ghost"],
  ["Destructif", "destructive"],
] as const;

const BUTTON_STATES = ["Repos", "Survol", "Focus", "Désactivé", "Chargement"] as const;

/** Buttons, then badges and tags. */
export function Buttons() {
  return (
    <>
      <Section id="boutons" title="Boutons" note="Un seul bouton plein par zone. Une icône seule exige un aria-label. Le rouge confirme la suppression définitive d'une réunion, rien d'autre.">
        <For each={BUTTON_TYPES}>
          {([penpot, variant]) => (
            <Specimen label={penpot}>
              <For each={BUTTON_STATES}>
                {(state) => (
                  <Button
                    data-variant={variant}
                    data-g-state={state === "Survol" || state === "Focus" ? state : undefined}
                    data-pending={state === "Chargement" ? "" : undefined}
                    disabled={state === "Désactivé"}
                  >
                    {state}
                  </Button>
                )}
              </For>
            </Specimen>
          )}
        </For>
        <Specimen label="Tailles : petit 32 · moyen 38 · grand 46">
          <Button data-variant="solid" data-size="sm">
            Petit
          </Button>
          <Button data-variant="solid">Moyen</Button>
          <Button data-variant="solid" data-size="lg">
            Grand
          </Button>
        </Specimen>
        <Specimen label="Bouton icône (36 × 36) · Puce de raccourci">
          <Button class="icon-button" aria-label="Fermer">
            <Icon name="x" />
          </Button>
          <Button class="icon-button" data-g-state="Focus" aria-label="Modifier le titre">
            <Icon name="pencil" />
          </Button>
          <kbd class="kbd">⌘K</kbd>
          <kbd class="kbd">⌥⌘R</kbd>
        </Specimen>
      </Section>

      <Section id="etiquettes" title="Chips, tags et statuts">
        <Specimen label="Badge · neutre, noté par vous, compteur">
          <span class="badge">
            Prêt
          </span>
          <span class="badge" data-tone="human">
            Noté par vous
          </span>
          <span class="count">2</span>
        </Specimen>
        <Specimen label="Puce de temps · Repos, Survol, Lecture">
          <button type="button" class="citation">
            <Icon name="play" size={12} filled />
            04:32
          </button>
          <button type="button" class="citation" data-g-state="Survol">
            <Icon name="play" size={12} filled />
            04:32
          </button>
          <button type="button" class="citation" data-playing="">
            <Icon name="play" size={12} filled />
            04:32
          </button>
        </Specimen>
        <Specimen label="Tags de note">
          <span class="badge">/décision</span>
          <span class="badge">/action</span>
          <span class="badge">/question</span>
          <span class="badge">/important</span>
        </Specimen>
        <Specimen label="Statut d'une action">
          <For each={["draft", "pending_review", "approved", "executed", "rejected", "failed"] as ActionStateDto[]}>{(state) => <StatePill state={state} />}</For>
        </Specimen>
        <Specimen label="Cartes">
          <div class="surface g-card">
            <strong>Carte</strong>
            <span class="g-note">Fond taupe, sans filet ni ombre, rayon 20.</span>
            <span class="badge">Autorisé</span>
          </div>
        </Specimen>
      </Section>
    </>
  );
}
