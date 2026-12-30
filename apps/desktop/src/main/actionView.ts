import type { ActionCardDto, ActionStateDto } from "@followgrid/protocol-ts";

export type KindId = "email" | "crm" | "task" | "webhook" | "other";

const KINDS: Record<string, { id: KindId }> = {
  gmail_draft: { id: "email" },
  hubspot_note: { id: "crm" },
  linear_issue: { id: "task" },
  webhook: { id: "webhook" },
};

export const kindOf = (kind: string): { id: KindId } => KINDS[kind] ?? { id: "other" };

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

/** The newest version of each card at the place it had on screen; new ones come last. */
export function keepPlace<T extends { id: string }>(shown: readonly T[], latest: readonly T[]): T[] {
  const byId = new Map(latest.map((item) => [item.id, item]));
  const known = new Set(shown.map((item) => item.id));
  return [...shown.flatMap((item) => byId.get(item.id) ?? []), ...latest.filter((item) => !known.has(item.id))];
}

/** The queue's rows: a card that waited stays once decided, as its receipt; one already decided is not added. */
export function queueRows<T extends { id: string; state: ActionStateDto }>(shown: readonly T[], latest: readonly T[]): T[] {
  const known = new Set(shown.map((card) => card.id));
  return keepPlace(shown, latest).filter((card) => known.has(card.id) || card.state === "pending_review");
}

/** The card to decide after this one: the next waiting below it, else the first one left; `null` when none is. */
export function nextWaiting(cards: readonly { id: string; state: ActionStateDto }[], decided: string): string | null {
  const waiting = (card: { id: string; state: ActionStateDto }) => card.state === "pending_review" && card.id !== decided;
  const below = cards.slice(cards.findIndex((card) => card.id === decided) + 1);
  return (below.find(waiting) ?? cards.find(waiting))?.id ?? null;
}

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
