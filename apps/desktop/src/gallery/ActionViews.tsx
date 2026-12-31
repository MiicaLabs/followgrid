import { Button } from "@ui-sdk/solid/button";
import { For, Show } from "solid-js";
import type { ActionStateDto } from "@followgrid/protocol-ts";
import { ActionCards } from "../actions/ActionCards";
import { ActionCardView } from "../actions/ActionCardView";
import { ActionsQueue } from "../actions/ActionsQueue";
import { StatePill } from "../components/StatePill";
import { card } from "./samples";
import { Section, Specimen } from "./Section";

const LIFECYCLE: ActionStateDto[] = ["draft", "pending_review", "approved", "executed", "rejected", "failed"];

/** The follow-up actions, from draft to done. */
export function ActionViews() {
  return (
    <Section id="actions" title="Carte d'action" note="Le produit propose, l'humain décide : seule la fenêtre principale peut valider.">
      <Specimen label="Cycle de vie">
        <ol class="g-lifecycle" aria-label="Cycle de vie d'une action">
          <For each={LIFECYCLE}>
            {(state, index) => (
              <li>
                <StatePill state={state} />
                <Show when={index() < LIFECYCLE.length - 1}>
                  <span aria-hidden="true">→</span>
                </Show>
              </li>
            )}
          </For>
        </ol>
      </Specimen>
      <ul class="g-cards">
        <ActionCardView
          card={card("pending_review")}
          actions={
            <>
              <Button data-variant="solid">Valider l'e-mail</Button>
              <Button data-variant="ghost">Écarter</Button>
            </>
          }
        />
        <ActionCardView card={card("executed")} />
        <ActionCardView
          card={card("failed", { last_error: "gmail: HTTP 503 Service Unavailable" })}
          actions={<Button data-variant="solid">Valider l'e-mail</Button>}
        />
      </ul>
      <Specimen label="Rail · Actions de suivi (3.1)">
        <div class="g-detail" style={{ width: "330px" }}>
          <ActionCards
            cards={[
              card("pending_review", { source_quote: null }),
              card("pending_review", {
                id: "card-crm",
                kind: "hubspot_note",
                title: "Note CRM",
                source_quote: null,
                payload_json:
                  '{"company":"Atelier Nord · Renouvellement 2027","title":"Résumé de l\'appel et prochaine étape","text":"Décision : release le 14. Prochaine étape : démo de l\'export le 12 avec Claire."}',
              }),
              card("pending_review", {
                id: "card-hook",
                kind: "webhook",
                title: "Prévenir l'équipe",
                source_quote: null,
                payload_json: '{"url":"https://hooks.example.test/followgrid"}',
              }),
              card("rejected", { id: "card-task", kind: "linear_issue", title: "Tâche", source_quote: null, payload_json: '{"project":"Marc","title":"Préparer l\'export Markdown des notes","description":"Échéance : jeudi 11 décembre."}' }),
            ]}
            onCard={() => undefined}
          />
        </div>
      </Specimen>
      <Specimen label="Actions à valider · toutes les réunions">
        <div class="g-detail" style={{ width: "566px" }}>
          <ActionsQueue meetings={[]} tick={0} onOpen={() => undefined} />
        </div>
      </Specimen>
    </Section>
  );
}
