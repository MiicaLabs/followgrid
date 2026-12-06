import type { ExportOptionsDto } from "@followgrid/protocol-ts";

/** A made-up meeting as Markdown, with the parts the options keep. */
function sampleMarkdown(options: ExportOptionsDto): string {
  const at = (clock: string) => (options.timestamps ? ` [${clock}]` : "");
  const lines = ["# Point architecture release v1", "", "2026-12-05 10:30 UTC · 18:02", ""];
  if (options.summary) {
    lines.push(
      options.mark_ai ? "## Compte rendu (généré par IA)" : "## Compte rendu",
      "",
      "Point d'étape avant la release : on fige le périmètre de la v1 et la date.",
      "",
      "### Décisions",
      "",
      `- Date de release maintenue au 14 décembre${at("04:12")}`,
      `- Périmètre figé vendredi${at("07:45")}`,
      "",
    );
  }
  if (options.notes) {
    lines.push(
      "## Vos notes",
      "",
      `- ${at("04:12").trim()} Décision : on garde le 14. Je confirme à Claire ce soir.`.replace("-  ", "- "),
      `- ${at("11:02").trim()} Marc doute sur l'export PDF, à creuser avant jeudi.`.replace("-  ", "- "),
      "",
    );
  }
  if (options.actions) lines.push("## Actions validées", "", "- [x] Tâche Linear · Préparer l'export Markdown", "");
  if (options.transcript) {
    lines.push("## Transcription", "", "- **Vous:** On commence par le périmètre.", "- **Les autres:** D'accord, je partage l'écran.");
  }
  return lines.join("\n").trimEnd() + "\n";
}

/**
 * Answers the few commands the gallery's export dialog sends, so it works in a plain browser.
 * The shell is not there: this stands in for it and is never part of the app.
 */
export function installTauriMock() {
  (window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
    invoke: async (command: string, args?: { command?: { type: string; options?: ExportOptionsDto } }) => {
      if (command === "export_destinations") return { downloads: "Downloads", last: "Notes" };
      if (command === "export_markdown_file") return "2026-12-05 Point architecture release v1.md";
      if (command === "dispatch" && args?.command?.type === "export_markdown") {
        const plain: ExportOptionsDto = {
          summary: true,
          notes: true,
          actions: false,
          timestamps: true,
          transcript: true,
          mark_ai: false,
          language: "en",
        };
        return { kind: "markdown", data: sampleMarkdown(args.command.options ?? plain) };
      }
      throw new Error(`The gallery does not answer "${command}"`);
    },
  };
}
