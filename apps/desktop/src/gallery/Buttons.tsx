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
      <Section id="boutons" title="Boutons" note="Un seul bouton plein par zone. Une icône seule exige un aria-label. Penpot : Bouton, Primaire / Secondaire / Fantôme / Destructif x Repos / Survol / Focus / Désactivé / Chargement.">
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
        <Specimen label="Tailles : compact 28 · défaut 32 · grand 40">
          <Button data-variant="solid" data-size="sm">
            Compact
          </Button>
          <Button data-variant="solid">Défaut</Button>
          <Button data-variant="solid" data-size="lg">
            Grand
          </Button>
        </Specimen>
        <Specimen label="Bouton icône (32 × 32) · Puce de raccourci">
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
        <Specimen label="Badge · Statut, Local, Humain, IA, Neutre">
          <span class="badge" data-tone="status">
            Prêt
          </span>
          <span class="badge">Local</span>
          <span class="badge" data-tone="human">
            Noté par vous
          </span>
          <span class="badge">IA</span>
          <span class="badge">Neutre</span>
          <span class="count">2</span>
          <span class="dev-pill">En développement</span>
        </Specimen>
        <Specimen label="Puce de temps · Repos, Survol, Lecture">
          <button type="button" class="citation">
            <Icon name="play" size={14} filled />
            04:32
          </button>
          <button type="button" class="citation" data-g-state="Survol">
            <Icon name="play" size={14} filled />
            04:32
          </button>
          <button type="button" class="citation" data-playing="">
            <Icon name="play" size={14} filled />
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
            <strong>Carte posée</strong>
            <span class="g-note">Fond canvas, filet, rayon 16.</span>
          </div>
          <div class="surface g-card" data-raised="">
            <strong>Carte blanche</strong>
            <span class="g-note">Fond canvas, filet, rayon 16.</span>
          </div>
        </Specimen>
      </Section>
    </>
  );
}
