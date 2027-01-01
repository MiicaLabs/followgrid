import type { AiSettingsDto, ExportOptionsDto, ModelDto } from "@followgrid/protocol-ts";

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
    lines.push("## Transcription", "", "- **Vous:** On commence par le périmètre.", "- **Participants à l'appel:** D'accord, je partage l'écran.");
  }
  return lines.join("\n").trimEnd() + "\n";
}

/** The same sample as the lines of a PDF or DOCX page: the Markdown without its signs. */
function samplePage(options: ExportOptionsDto) {
  const kinds: Record<string, string> = { "#": "title", "##": "heading", "###": "subheading", "-": "item" };
  return sampleMarkdown(options)
    .split("\n")
    .filter(Boolean)
    .map((line) => {
      const [, mark = "", text = ""] = /^(#+|-)? ?(.*)$/.exec(line) ?? [];
      return { kind: kinds[mark] ?? (text.includes("UTC") ? "meta" : "text"), text: text.replaceAll("**", "") };
    });
}

const model = (extra: Partial<ModelDto>): ModelDto => ({
  id: "m",
  family: "stt",
  name: "",
  size_bytes: 0,
  min_ram_gb: 4,
  license: "Apache-2.0",
  recommended: false,
  installed: false,
  load_failed: false,
  installing: false,
  downloaded_bytes: 0,
  ...extra,
});

const MODELS: ModelDto[] = [
  model({ id: "parakeet", name: "Parakeet TDT 0.6B v3", size_bytes: 673e6, recommended: true, installed: true }),
  model({ id: "e5", family: "embeddings", name: "multilingual-e5-small", size_bytes: 487e6 }),
];

/** Settings as board 3.6 draws them: a cloud summary with Google Gemini and a stored key. */
let ai: AiSettingsDto = {
  speech_engine: "local",
  summary_engine: "cloud",
  summary_language: "auto",
  local_strict: false,
  base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
  model: "gemini-2.5-flash-lite",
  stt_base_url: null,
  stt_model: null,
  key_stored: true,
  stt_key_stored: false,
};

/** The settings, changed the way the daemon would for the commands the AI screen sends. */
function aiReply(command: Record<string, unknown>): AiSettingsDto {
  if (command.type === "local_strict_set") ai = { ...ai, local_strict: command.on === true };
  if (command.type === "ai_key_set" || command.type === "ai_key_clear")
    ai = { ...ai, [command.transcription ? "stt_key_stored" : "key_stored"]: command.type === "ai_key_set" };
  if (command.type === "ai_settings_set") {
    ai = {
      ...ai,
      speech_engine: command.speech_engine as AiSettingsDto["speech_engine"],
      summary_engine: command.summary_engine as AiSettingsDto["summary_engine"],
      summary_language: command.summary_language as string,
      ...(typeof command.base_url === "string" ? { base_url: command.base_url, model: command.model as string } : {}),
      ...(typeof command.stt_base_url === "string"
        ? { stt_base_url: command.stt_base_url, stt_model: command.stt_model as string, stt_key_stored: command.stt_base_url === ai.base_url && ai.key_stored }
        : {}),
    };
  }
  return ai;
}

let general = { login: "off", notify_ready: false };
let shortcut = { accelerator: "CmdOrCtrl+Alt+R", active: true };

const AI_COMMANDS = ["ai_settings_get", "ai_settings_set", "local_strict_set", "ai_key_set", "ai_key_clear"];

/**
 * Answers the few commands the gallery's export dialog sends, so it works in a plain browser.
 * The shell is not there: this stands in for it and is never part of the app.
 */
export function installTauriMock() {
  (window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
    transformCallback: () => 0,
    metadata: { currentWindow: { label: "main" }, currentWebview: { windowLabel: "main", label: "main" } },
    invoke: async (command: string, args?: { command?: { type: string; options?: ExportOptionsDto } }) => {
      if (command.startsWith("plugin:event|")) return 0;
      if (command === "dispatch" && args?.command && AI_COMMANDS.includes(args.command.type)) {
        return { kind: "ai_settings", data: aiReply(args.command) };
      }
      if (command === "dispatch" && args?.command?.type === "ai_models_list") {
        return { kind: "ai_models", data: ["gemini-2.5-flash-lite", "gemini-2.5-flash"] };
      }
      if (command === "dispatch" && args?.command?.type === "models_list") return { kind: "models", data: MODELS };
      if (command === "dispatch" && args?.command?.type === "permissions_get") {
        return {
          kind: "permissions",
          data: [
            { kind: "microphone", status: "granted", settings_url: "x-apple.systempreferences:" },
            { kind: "system_audio", status: "granted", settings_url: "x-apple.systempreferences:" },
          ],
        };
      }
      if (command === "dispatch" && args?.command?.type.startsWith("audio_test_")) return { kind: "ack" };
      if (command === "general_get") return general;
      if (command === "login_set") {
        general = { ...general, login: (args as unknown as { on: boolean }).on ? "on" : "off" };
        return general;
      }
      if (command === "notify_ready_set") {
        general = { ...general, notify_ready: (args as unknown as { on: boolean }).on };
        return general;
      }
      if (command === "shortcut_get") return shortcut;
      if (command === "shortcut_set") {
        shortcut = { accelerator: (args as { accelerator: string }).accelerator, active: true };
        return shortcut;
      }
      if (command === "plugin:notification|notify") return null;
      if (command === "export_destinations") return { downloads: "Downloads", last: "Notes" };
      if (command === "export_preview") return samplePage((args as unknown as { options: ExportOptionsDto }).options);
      if (command === "export_file") return "2026-12-05 Point architecture release v1.md";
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
