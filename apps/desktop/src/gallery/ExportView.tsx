import { Button } from "@ui-sdk/solid/button";
import { toast as appToast } from "@ui-sdk/solid/toast";
import { createSignal } from "solid-js";
import { ExportDialog } from "../meeting/ExportDialog";
import { Section } from "./Section";

/** The export dialog, behind the button that opens it. */
export function ExportView(props: { onChoice: (choice: string) => void }) {
  const [exporting, setExporting] = createSignal(false);

  return (
    <Section
      id="export"
      title="Export"
      note="Le dialogue d'export (860 de large) avec la réunion d'exemple servie par la galerie : page pour PDF et DOCX, source pour Markdown."
    >
      <Button data-variant="solid" onClick={() => setExporting(true)}>
        Ouvrir l'export
      </Button>
      <ExportDialog
        open={exporting()}
        onClose={() => setExporting(false)}
        meetingId="m3"
        title="Point architecture release v1"
        startedAtMs={1_796_466_600_000}
        durationMs={1_082_000}
        transcriptWords={2_873}
        onCopied={() => undefined}
        onSaved={(name, folder, format) => appToast({ id: "export", title: `Export ${format} enregistré`, description: `${folder} · ${name}`, action: { label: "Afficher", onAction: () => props.onChoice("Afficher") } })}
      />
    </Section>
  );
}
