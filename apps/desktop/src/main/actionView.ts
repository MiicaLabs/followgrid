import type { ActionCardDto, ActionStateDto } from "@followgrid/protocol-ts";
import type { IconName } from "../components/Icon";

export type KindId = "email" | "crm" | "task" | "webhook" | "other";

const KINDS: Record<string, { id: KindId; icon: IconName }> = {
  gmail_draft: { id: "email", icon: "mail" },
  hubspot_note: { id: "crm", icon: "contact" },
  linear_issue: { id: "task", icon: "square-check" },
  webhook: { id: "webhook", icon: "webhook" },
};

export const kindOf = (kind: string): { id: KindId; icon: IconName } => KINDS[kind] ?? { id: "other", icon: "send" };

export interface ActionBannerSummary {
  waiting: number;
  total: number;
  pendingKinds: KindId[];
}

/** Counts pending follow-up cards and lists their distinct kinds in first-seen order. */
export function actionBannerSummary(cards: readonly Pick<ActionCardDto, "state" | "kind">[]): ActionBannerSummary {
  let waiting = 0;
  const seen = new Set<KindId>();
  const pendingKinds: KindId[] = [];
  for (const card of cards) {
    if (card.state !== "pending_review") continue;
    waiting += 1;
    const kind = kindOf(card.kind).id;
    if (!seen.has(kind)) {
      seen.add(kind);
      pendingKinds.push(kind);
    }
  }
  return { waiting, total: cards.length, pendingKinds };
}

export const stateIcon: Record<ActionStateDto, IconName> = {
  draft: "pencil",
  pending_review: "sparkles",
  approved: "check",
  executed: "check",
  rejected: "x",
  failed: "circle-alert",
};

export interface Preview {
  /** Who or what the action targets, when the payload says. */
  destination: string | null;
  /** First line of the preview: a subject or a title. */
  heading: string | null;
  excerpt: string | null;
  /** The payload as it is, shown only when none of the known keys is present. */
  raw: string | null;
}

const HEADING = ["subject", "title", "name", "summary"];
const EXCERPT = ["body", "text", "content", "description", "note"];
const DESTINATION = ["to", "recipient", "company", "project", "deal", "team"];

/** A string value, or the strings of an array joined; anything else is no value. */
function text(value: unknown): string | null {
  if (typeof value === "string") return value.trim() === "" ? null : value.trim();
  if (Array.isArray(value)) {
    const parts = value.filter((part): part is string => typeof part === "string" && part.trim() !== "");
    return parts.length > 0 ? parts.join(", ") : null;
  }
  return null;
}

const firstOf = (payload: Record<string, unknown>, keys: string[]): string | null => {
  for (const key of keys) {
    const value = text(payload[key]);
    if (value) return value;
  }
  return null;
};

/** The payload is written by an agent: read what it names, never assume a shape. */
export function previewOf(payloadJson: string): Preview {
  let parsed: unknown;
  try {
    parsed = JSON.parse(payloadJson);
  } catch {
    return { destination: null, heading: null, excerpt: null, raw: payloadJson.trim() || null };
  }
  if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
    return { destination: null, heading: null, excerpt: null, raw: payloadJson.trim() || null };
  }
  const payload = parsed as Record<string, unknown>;
  const heading = firstOf(payload, HEADING);
  const excerpt = firstOf(payload, EXCERPT);
  const empty = Object.keys(payload).length === 0;
  return {
    destination: firstOf(payload, DESTINATION),
    heading,
    excerpt,
    raw: heading || excerpt || empty ? null : JSON.stringify(payload, null, 2),
  };
}
