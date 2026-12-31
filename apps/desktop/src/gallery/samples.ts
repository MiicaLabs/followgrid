import type { ActionCardDto, ActionStateDto, AiSettingsDto, MeetingDto, MeetingSummaryDto, NoteDto, SegmentDto } from "@followgrid/protocol-ts";
import type { MeetingGroup } from "../sidebar/meetingGroups";

export const SAMPLE_GROUPS: MeetingGroup[] = [
  {
    label: "Today",
    rows: [
      { id: "m4", label: "Appel en cours", detail: "10:12 · in progress", orb: "recording", transcribed: false },
      { id: "m5", label: "Démo produit", transcribed: false, detail: "09:50 · Transcribing · 42 %", preparing: [0.42, 0, 0] },
      { id: "m3", label: "Point produit — roadmap T1", share: 42, transcribed: true, detail: "09:30 · 42 min · 3 decisions" },
    ],
  },
  {
    label: "Yesterday",
    rows: [
      { id: "m2", label: "Appel client — Atelier Rive", share: 65, transcribed: true, detail: "16:00 · 1 h 05 · 2 actions to review" },
      { id: "m1", label: "Revue hebdo équipe", share: 30, transcribed: true, detail: "11:00 · 28 min · to review" },
    ],
  },
  {
    label: "Thursday 3 December",
    rows: [{ id: "m0", label: "Point budget", share: 55, transcribed: true, detail: "14:30 · 55 min · 1 decision" }],
  },
];

export const card = (state: ActionStateDto, extra: Partial<ActionCardDto> = {}): ActionCardDto => ({
  id: `card-${state}`,
  meeting_id: "m3",
  kind: "gmail_draft",
  state,
  title: "Envoyer le récapitulatif au client",
  payload_json:
    '{"to":"Claire Dubois · Atelier Nord","subject":"Objet : Suite à notre échange du 5 décembre","body":"Bonjour Claire, merci pour votre temps. Comme convenu, voici le récapitulatif des trois points et la date de la démo."}',
  source_quote: "On s'engage à livrer la maquette vendredi.",
  last_error: null,
  ...extra,
});

export const SAMPLE_AI = {
  summary_engine: "cloud",
  summary_language: "fr",
  base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
} as AiSettingsDto;

/** A call being prepared at `stage`; the transcription is 42 % done with about a minute and a half left. */
export const preparing = (stage: "transcribing" | "summarizing" | "indexing") =>
  ({
    status: "preparing",
    transcript_state: stage === "transcribing" ? "pending" : "done",
    summary_state: "pending",
    preparation: { stage, done_ms: 42_000, total_ms: 100_000, eta_ms: 90_000 },
  }) as MeetingDto;

const item = (text: string, at: number, noted = false) => ({ text, noted, citations: [{ kind: "segment", at_ms: at }] });

/** A made-up summary for the notes view, in the words of board 3.1. */
export const SAMPLE_SUMMARY: MeetingSummaryDto = {
  version: 1,
  created_at_ms: 0,
  model: "sample",
  truncated: false,
  overview: "Point d'étape avant la release v1. L'équipe confirme la date du 14 et fige le périmètre vendredi.",
  decisions: [item("Date de release maintenue au 14 décembre.", 252_000, true), item("Périmètre figé vendredi.", 580_000)],
  action_items: [item("Marc prépare l'export Markdown pour la démo.", 845_000)],
  open_questions: [],
};

export const SAMPLE_NOTES: NoteDto[] = [
  { timestamp_ms: 252_000, tag: "decision", doc_json: "{}", content_md: "on garde le 14. Je confirme à Claire ce soir." },
  { timestamp_ms: 662_000, tag: null, doc_json: "{}", content_md: "Marc doute sur l'export PDF, à creuser avant jeudi." },
];

const seg = (source: "mic" | "system", start_ms: number, end_ms: number, text: string): SegmentDto => ({ source, start_ms, end_ms, text });

/** A made-up call for the transcript tab, in the words of board 3.2. */
export const SAMPLE_SEGMENTS: SegmentDto[] = [
  seg("mic", 242_000, 270_000, "Bon, sur la release : je propose qu'on tienne le 14, ça laisse une semaine de recette."),
  seg("system", 275_000, 300_000, "Ça me va si on fige le périmètre vendredi. Après, plus aucun ajout, même petit."),
  seg("mic", 252_000 + 30_000, 340_000, "D'accord, on garde le 14 et on fige vendredi. Je le note."),
  seg("system", 345_000, 380_000, "Côté client, Claire insiste surtout pour que l'export des notes soit prêt pour la démo du 12."),
];

export const SAMPLE_MARKS: NoteDto[] = [
  { timestamp_ms: 252_000, tag: "decision", doc_json: "{}", content_md: "On garde le 14, périmètre figé vendredi" },
  { timestamp_ms: 662_000, tag: "question", doc_json: "{}", content_md: "Export PDF : faisable avant jeudi ?" },
];
