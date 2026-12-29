import type { ActionCardDto, MeetingDto, MeetingSummaryDto, NoteDto, SegmentDto } from "@followgrid/protocol-ts";
import type { MeetingGroup } from "../../components/Sidebar";

/** A made-up week of meetings, in French. */
export const GROUPS: MeetingGroup[] = [
  {
    label: "Aujourd'hui",
    rows: [{ id: "m3", label: "Point projet — Atelier Nord", time: "09:30", detail: "42 min · 2 actions à valider" }],
  },
  {
    label: "Hier",
    rows: [
      { id: "m2", label: "Appel client — Atelier Rive", time: "16:00", detail: "1 h 05 · 1 décision" },
      { id: "m1", label: "Revue hebdo de l'équipe", time: "11:00", detail: "28 min · compte rendu à revoir" },
    ],
  },
];

/** A sound that is not reaching the recording, and what to do about it. */
export const NOT_HEARD = {
  call: "On n'entend pas le son de l'appel depuis 1 min. Vérifiez que l'appel s'entend sur cet ordinateur.",
  mic: "On n'entend pas votre micro depuis 1 min. Vérifiez le micro choisi sur ce Mac.",
};

export const MEETING = {
  title: "Point projet — Atelier Nord",
  meta: "Samedi 5 décembre · 09:30 · 42 min",
};

const item = (text: string, at: number) => ({ text, noted: false, citations: [{ kind: "segment", at_ms: at }] });

export const SUMMARY: MeetingSummaryDto = {
  version: 1,
  created_at_ms: 0,
  model: "exemple",
  truncated: false,
  overview:
    "Point d'étape avant la livraison. L'équipe confirme la date du 14 décembre et fige le périmètre vendredi. La démonstration de l'export des notes est prévue le 12 avec Claire.",
  decisions: [item("La livraison reste le 14 décembre.", 252_000), item("Le périmètre est figé vendredi.", 580_000)],
  action_items: [item("Marc prépare l'export des notes pour la démonstration.", 845_000)],
  open_questions: [],
};

export const READY = { status: "ready" } as MeetingDto;

const said = (source: SegmentDto["source"], from: number, to: number, text = ""): SegmentDto => ({
  source,
  start_ms: from * 1000,
  end_ms: to * 1000,
  text,
});

/** Who spoke when over the 42 minutes. */
export const SEGMENTS: SegmentDto[] = [
  said("system", 4, 190, "On commence par la date. J'ai besoin d'une réponse ferme avant jeudi."),
  said("mic", 196, 262, "On garde le 14 décembre. Je vous le confirme par écrit ce soir."),
  said("system", 268, 520, "Très bien. Il reste le périmètre : on ne peut plus rien ajouter après vendredi."),
  said("mic", 528, 610, "D'accord, on fige vendredi. Ce qui n'est pas prêt passera en janvier."),
  said("system", 622, 840, "Pour la démonstration, je veux voir mes propres notes, pas un exemple."),
  said("mic", 848, 1040, "Marc, tu prépares l'export des notes pour la démonstration du 12 ?"),
  said("system", 1052, 1390, "Oui. J'ai un doute sur l'export PDF, je vous dis ça avant jeudi."),
  said("mic", 1400, 1560, "Très bien, le PDF sera confirmé jeudi."),
  said("system", 1580, 1850, "Il faut aussi prévoir un quart d'heure pour mes questions."),
  said("mic", 1870, 2190, "Je réserve la salle et j'envoie l'invitation demain matin."),
  said("system", 2210, 2330, "Parfait. On se revoit lundi pour un dernier passage."),
  said("mic", 2350, 2510, "Ça marche. Merci à tous, à lundi."),
];

export const DURATION = 2_520_000;

/** The people told apart after the call: the user, then the others in the order they first speak. */
export const PEOPLE = ["Vous", "Intervenant 1", "Intervenant 2", "Intervenant 3"];
/** Who says each of SEGMENTS, as an index into PEOPLE. */
export const WHO = [1, 0, 2, 0, 1, 0, 3, 0, 1, 0, 2, 0];

const note = (at: number, tag: string | null, content_md: string): NoteDto => ({
  timestamp_ms: at * 1000,
  tag,
  doc_json: "",
  content_md,
});

export const NOTES: NoteDto[] = [
  note(252, "decision", "on garde le 14. Je confirme à Claire ce soir."),
  note(662, null, "Marc doute sur l'export PDF, à voir avant jeudi."),
];

const card = (id: string, kind: string, title: string, payload: object): ActionCardDto => ({
  id,
  meeting_id: "m3",
  kind,
  state: "pending_review",
  title,
  payload_json: JSON.stringify(payload),
  source_quote: null,
  last_error: null,
});

/** The two proposals waiting after the call, with their whole text. */
export const CARDS: ActionCardDto[] = [
  card("c1", "gmail_draft", "Envoyer le récapitulatif au client", {
    to: "Claire Dubois · Atelier Nord",
    subject: "Suite à notre point du 5 décembre",
    body: "Bonjour Claire,\n\nMerci pour votre temps. Comme convenu, la livraison reste fixée au 14 décembre et le périmètre est figé vendredi. Ce qui ne sera pas prêt passera en janvier.\n\nJe vous montre l'export des notes le 12. Si un point vous semble manquer, répondez-moi avant jeudi.\n\nBien à vous,\nMarc",
  }),
  card("c2", "linear_issue", "Préparer l'export des notes", {
    team: "Produit",
    title: "Préparer l'export des notes pour la démonstration",
    description: "Pour le 12 décembre. Vérifier le rendu PDF avant jeudi et signaler à Claire ce qui ne sera pas prêt.",
  }),
];
