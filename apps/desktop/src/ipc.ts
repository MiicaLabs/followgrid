import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  ActionCardDto,
  Command,
  Event,
  MeetingDto,
  SearchHitDto,
} from "@followgrid/protocol-ts";

/** Event name the shell emits to every window; a plain string, not a URL. */
export const EVENT_CHANNEL = "followgrid-event";

/** Serialized daemon reply: `{ kind, data }`, with no `data` for an acknowledgement. */
export type CommandReply =
  | { kind: "ack" }
  | { kind: "meeting"; data: MeetingDto }
  | { kind: "meetings"; data: MeetingDto[] }
  | { kind: "action_card"; data: ActionCardDto }
  | { kind: "search_hits"; data: SearchHitDto[] };

export type ReplyKind = CommandReply["kind"];

/** The shell rejects with a plain string; anything else is a webview-side failure. */
export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return "Unexpected error";
}

export function dispatch(command: Command): Promise<CommandReply> {
  return invoke<CommandReply>("dispatch", { command });
}

/** Dispatches and checks the reply kind, so callers get a narrowed payload. */
export async function dispatchExpecting<K extends ReplyKind>(
  command: Command,
  kind: K,
): Promise<Extract<CommandReply, { kind: K }>> {
  const reply = await dispatch(command);
  if (reply.kind !== kind) {
    throw new Error(`Unexpected reply "${reply.kind}", expected "${kind}"`);
  }
  return reply as Extract<CommandReply, { kind: K }>;
}

/** Resolves to the function that stops listening. */
export function subscribe(handler: (event: Event) => void): Promise<() => void> {
  return listen<Event>(EVENT_CHANNEL, (message) => handler(message.payload));
}
