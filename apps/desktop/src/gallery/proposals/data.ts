import type { MeetingDto, MeetingSummaryDto } from "@followgrid/protocol-ts";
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
