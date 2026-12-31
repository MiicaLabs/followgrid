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

export interface Field {
  key: string;
  /** Empty when the key holds nothing. */
  value: string;
  /** Not words: shown as the JSON it is. */
  nested: boolean;
}

export interface Preview {
  /** Who or what the action targets, when the payload says, and under which key. */
  destination: string | null;
  destinationKey: string | null;
  /** A subject or a title. */
  heading: string | null;
  excerpt: string | null;
  /** Who receives it, in reading order. */
  recipients: Field[];
  /** Every other key: nothing of a payload goes unshown. */
  fields: Field[];
  /** The payload as it is, when it is not an object with keys to name. */
  raw: string | null;
}

const HEADING = ["subject", "title", "name", "summary"];
const EXCERPT = ["body", "text", "content", "description", "note"];
const DESTINATION = ["to", "recipient", "company", "project", "deal", "team"];
const RECIPIENTS = ["to", "recipient", "cc", "bcc"];

/** Outside text, with the characters that reorder what follows them written out. */
export const plain = (value: string): string =>
  value.replace(/[\u202A-\u202E\u2066-\u2069]/g, (mark) => `[U+${mark.charCodeAt(0).toString(16).toUpperCase()}]`);

/** A string, or a list of strings joined; `null` for anything this would lose a part of. */
function words(value: unknown): string | null {
  const parts = Array.isArray(value) ? value : [value];
  const whole = parts.length > 0 && parts.every((part) => typeof part === "string" && part.trim() !== "");
  return whole ? plain(parts.join(", ").trim()) : null;
}

function fieldOf(key: string, value: unknown): Field {
  const text = words(value) ?? (typeof value === "number" || typeof value === "boolean" ? String(value) : null);
  if (text !== null) return { key, value: text, nested: false };
  const empty = value === null || value === "" || (Array.isArray(value) && value.length === 0);
  return { key, value: empty ? "" : plain(JSON.stringify(value, null, 2)), nested: !empty };
}

/** The payload is written by an agent: read what it names, never assume a shape. */
export function previewOf(payloadJson: string): Preview {
  let parsed: unknown;
  try {
    parsed = JSON.parse(payloadJson);
  } catch {
    parsed = undefined;
  }
  const none = { destination: null, destinationKey: null, heading: null, excerpt: null, recipients: [], fields: [] };
  if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) {
    return { ...none, raw: plain(payloadJson.trim()) || null };
  }
  const payload = parsed as Record<string, unknown>;
  const firstOf = (keys: string[]) => keys.find((key) => Object.hasOwn(payload, key) && words(payload[key]) !== null) ?? null;
  const [headingKey, excerptKey, destinationKey] = [firstOf(HEADING), firstOf(EXCERPT), firstOf(DESTINATION)];
  const rest = Object.keys(payload).filter((key) => key !== headingKey && key !== excerptKey);
  return {
    destination: destinationKey === null ? null : words(payload[destinationKey]),
    destinationKey,
    heading: headingKey === null ? null : words(payload[headingKey]),
    excerpt: excerptKey === null ? null : words(payload[excerptKey]),
    recipients: RECIPIENTS.filter((key) => rest.includes(key)).map((key) => fieldOf(key, payload[key])),
    fields: rest.filter((key) => !RECIPIENTS.includes(key)).map((key) => fieldOf(key, payload[key])),
    raw: null,
  };
}

/** The head line of a card or a row, and whether it already shows the destination whole. */
export interface Line {
  text: string;
  destination: boolean;
}

/** What a person reads under that line before deciding. */
export function contentOf(card: { title: string; payload_json: string }, line: Line) {
  const preview = previewOf(card.payload_json);
  const listed = (field: Field) => !(line.destination && field.key === preview.destinationKey);
  const title = plain(card.title);
  return {
    ...preview,
    recipients: preview.recipients.filter(listed),
    fields: preview.fields.filter(listed),
    /** The card's own title, when neither the line nor the subject says it. */
    title: title === line.text || title === preview.heading ? null : title,
    empty: !preview.heading && !preview.excerpt && !preview.raw && preview.recipients.length + preview.fields.length === 0,
  };
}
