import { For } from "solid-js";
import type { ActionStateDto } from "@followgrid/protocol-ts";
import { Badge, Count, Kbd } from "../components/Badge";
import { Button, ICON_BUTTON } from "../components/Button";
import { CARD } from "../components/card";
import { Icon } from "../components/Icon";
import { StatePill } from "../components/StatePill";
import { Citation } from "../components/Citation";
import { Section, Specimen } from "./Section";

const BUTTON_TYPES = [
  ["Primaire", "solid"],
  ["Secondaire", undefined],
  ["Fantôme", "ghost"],
  ["Destructif", "destructive"],
] as const;

const BUTTON_STATES = ["Repos", "Désactivé", "Chargement"] as const;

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
                    variant={variant}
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
          <Button variant="solid" size="sm">
            Petit
          </Button>
          <Button variant="solid">Moyen</Button>
          <Button variant="solid" size="lg">
            Grand
          </Button>
        </Specimen>
        <Specimen label="Bouton icône (36 × 36) · Puce de raccourci">
          <button type="button" class={ICON_BUTTON} aria-label="Fermer">
            <Icon name="x" />
          </button>
          <Kbd>⌘K</Kbd>
          <Kbd>⌥⌘R</Kbd>
        </Specimen>
      </Section>

      <Section id="etiquettes" title="Chips, tags et statuts">
        <Specimen label="Badge · neutre, noté par vous, compteur">
          <Badge>
            Prêt
          </Badge>
          <Badge tone="human">
            Noté par vous
          </Badge>
          <Count>2</Count>
        </Specimen>
        <Specimen label="Puce de temps · Repos, Lecture">
          <Citation atMs={272_000} kind="decision" onSeek={() => undefined} />
          <Citation atMs={272_000} kind="decision" playing onSeek={() => undefined} />
        </Specimen>
        <Specimen label="Tags de note">
          <Badge>/décision</Badge>
          <Badge>/action</Badge>
          <Badge>/question</Badge>
          <Badge>/important</Badge>
        </Specimen>
        <Specimen label="Statut d'une action">
          <For each={["draft", "pending_review", "approved", "executed", "rejected", "failed"] as ActionStateDto[]}>{(state) => <StatePill state={state} />}</For>
        </Specimen>
        <Specimen label="Cartes">
          <div class={`${CARD} flex w-144 flex-col items-start gap-1`}>
            <strong>Carte</strong>
            <span class="text-meta text-text-muted">Fond taupe, sans filet ni ombre, rayon 20.</span>
            <Badge>Autorisé</Badge>
          </div>
        </Specimen>
      </Section>
    </>
  );
}
