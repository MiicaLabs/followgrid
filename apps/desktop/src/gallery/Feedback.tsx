import { confirm } from "@ui-sdk/solid/alert-dialog";
import { Button } from "@ui-sdk/solid/button";
import { Progress, ProgressIndicator, ProgressLabel, ProgressTrack, ProgressValue } from "@ui-sdk/solid/progress";
import { createToaster, toast as appToast } from "@ui-sdk/solid/toast";
import { createSignal } from "solid-js";
import { Notice } from "../components/Notice";
import { showProblem } from "../components/Toasts";
import { DeleteDialog } from "../meeting/DeleteDialog";
import { warningProblem } from "../rules/problems";
import { card } from "./samples";
import { Section, Specimen } from "./Section";

/** The toasts of the design system page, apart from the app's own. */
export const toaster = createToaster();

/** Alerts, dialogs, toasts and progress. */
export function Feedback(props: { lastChoice: string; onChoice: (choice: string) => void }) {
  const [deleting, setDeleting] = createSignal(false);
  const showToasts = () => {
    appToast({
      id: "export",
      title: "Export Markdown enregistré",
      description: "Téléchargements · 2026-12-05 Point architecture release v1.md",
      action: { label: "Afficher", onAction: () => props.onChoice("Afficher") },
      duration: Infinity,
    });
    appToast({ id: "deleted", title: "Réunion supprimée définitivement", description: "Audio, transcription et notes effacés de cet ordinateur.", duration: Infinity });
  };

  const askConfirm = async () => {
    const yes = await confirm({
      title: "Delete this meeting?",
      description: "Its transcript, notes, actions and audio are erased from this device. This cannot be undone.",
      confirmLabel: "Delete",
    });
    props.onChoice(yes ? "Confirmé" : "Annulé");
  };

  return (
    <Section id="retours" title="Retours à l'utilisateur">
      <Specimen label="Alerte (icône + libellé, jamais la couleur seule)">
        <Notice role="alert">
          La capture est simulée : rien n'est enregistré depuis votre micro.
        </Notice>
      </Specimen>
      <Specimen label="Dialogue de confirmation · toast">
        <Button data-variant="destructive" onClick={askConfirm}>
          Supprimer la réunion…
        </Button>
        <Button onClick={() => toaster("Action validée en 1 clic", { action: { label: "Annuler", onAction: () => props.onChoice("Annulé via le toast") } })}>Afficher un toast</Button>
        <span class="g-note">
          Dernier choix : <code>{props.lastChoice}</code>
        </span>
      </Specimen>
      <Specimen label="Modale · Supprimer et toasts (page 04)">
        <Button data-variant="destructive" onClick={() => setDeleting(true)}>
          Supprimer… (modale)
        </Button>
        <Button onClick={showToasts}>Toasts export et suppression</Button>
        <Button
          onClick={() =>
            showProblem(
              warningProblem("summary_failed", "the summary could not be written: erreur de fournisseur : provider returned HTTP 400:"),
              () => props.onChoice("Réglages IA"),
            )
          }
        >
          Toast d'erreur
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
        <Progress value={60}>
          <ProgressLabel>Transcription</ProgressLabel>
          <ProgressValue />
          <ProgressTrack>
            <ProgressIndicator />
          </ProgressTrack>
        </Progress>
      </Specimen>
    </Section>
  );
}
