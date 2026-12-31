import { createSignal } from "solid-js";
import { Button } from "../components/Button";
import { ConfirmDialog } from "../components/ConfirmDialog";
import { DownloadBar } from "../components/DownloadBar";
import { Notice } from "../components/Notice";
import { StateCard } from "../components/StateCard";
import { showMessage, showProblem } from "../components/Toasts";
import { DeleteDialog } from "../meeting/DeleteDialog";
import { warningProblem } from "../rules/problems";
import { card } from "./samples";
import { Section, Specimen } from "./Section";

/** Alerts, dialogs, toasts and progress. */
export function Feedback(props: { lastChoice: string; onChoice: (choice: string) => void }) {
  const [deleting, setDeleting] = createSignal(false);
  const [removing, setRemoving] = createSignal(false);
  const showExported = () =>
    showMessage({
      id: "export",
      tone: "success",
      title: "Export PDF enregistré",
      text: "Dans Téléchargements.",
      action: { label: "Afficher", onAction: () => props.onChoice("Afficher") },
    });

  return (
    <Section id="retours" title="Retours à l'utilisateur">
      <Specimen label="Alerte (icône + libellé, jamais la couleur seule)">
        <Notice role="alert">
          La capture est simulée : rien n'est enregistré depuis votre micro.
        </Notice>
      </Specimen>
      <Specimen label="Carte d'état · l'erreur est dite en noir">
        <StateCard
          role="alert"
          title="Le compte rendu n'a pas pu être généré"
          text="Google Gemini n'a pas répondu à temps. La transcription et vos notes sont intactes."
        >
          <Button variant="solid">Régénérer</Button>
          <Button>Changer de fournisseur</Button>
        </StateCard>
        <StateCard title="Enregistrement interrompu" text="Il ne s'est pas terminé : il n'y a ni transcription ni compte rendu." />
      </Specimen>
      <Specimen label="Confirmer une suppression">
        <Button onClick={() => setRemoving(true)}>Supprimer un modèle…</Button>
        <span class="text-meta text-text-muted">
          Dernier choix : <code>{props.lastChoice}</code>
        </span>
        <ConfirmDialog
          open={removing()}
          title="Supprimer Multilingual E5 small ?"
          description="Le modèle est supprimé de cet ordinateur. Vous pourrez le télécharger à nouveau plus tard."
          confirmLabel="Supprimer"
          onClose={() => setRemoving(false)}
          onConfirm={() => props.onChoice("Confirmé")}
        />
      </Specimen>
      <Specimen label="Supprimer une réunion · messages">
        <Button onClick={() => setDeleting(true)}>Supprimer la réunion…</Button>
        <Button onClick={showExported}>Message de réussite</Button>
        <Button
          onClick={() =>
            showProblem(
              warningProblem("summary_failed", "the summary could not be written: erreur de fournisseur : provider returned HTTP 400:"),
              () => props.onChoice("Réglages IA"),
            )
          }
        >
          Message d'erreur
        </Button>
        <DeleteDialog
          open={deleting()}
          onClose={() => setDeleting(false)}
          onDelete={async () => props.onChoice("Supprimée")}
          title="Point architecture release v1"
          durationMs={1_082_000}
          notes={2}
          cards={[card("executed", { id: "card-done", kind: "linear_issue", title: "Tâche", source_quote: null, payload_json: "{}" })]}
        />
      </Specimen>
      <Specimen label="Progression">
        <DownloadBar percent={60} label="Téléchargement" />
        <DownloadBar percent={30} label="Préparation" waiting />
      </Specimen>
    </Section>
  );
}
