import { convertFileSrc, invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import type {
  ActionCardDto,
  AiSettingsDto,
  AudioAppsDto,
  AudioSettingsDto,
  CaptureDto,
  Command,
  CommandReply,
  DeletionSummaryDto,
  Event,
  ExportFormatDto,
  ExportOptionsDto,
  MeetingDto,
  MeetingSummaryDto,
  ModelDto,
  NoteDto,
  PermissionDto,
  PermissionKindDto,
  SegmentDto,
} from "@followgrid/protocol-ts";
import { t } from "./i18n";

/** Event name the shell emits to the windows that need it; a plain string, not a URL. */
export const EVENT_CHANNEL = "followgrid-event";

export type ReplyKind = CommandReply["kind"];

/** The shell rejects with a plain string; anything else is a webview-side failure. */
export function errorMessage(error: unknown): string {
  if (typeof error === "string") return error;
  if (error instanceof Error) return error.message;
  return t().errors.unexpected;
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

/** The meeting being recorded, for a window that opens after it started. */
export async function getCapture(): Promise<CaptureDto | null> {
  return (await dispatchExpecting({ type: "capture_get" }, "capture")).data;
}

export async function listMeetings(limit: number, offset = 0): Promise<MeetingDto[]> {
  const reply = await dispatchExpecting({ type: "list_meetings", limit, offset }, "meetings");
  return reply.data;
}

/** Nothing that ships creates a follow-up action yet: until something does, the app shows no trace of them. */
export const FOLLOW_UP_ACTIONS: boolean = false;

export async function listActionCards(meetingId: string): Promise<ActionCardDto[]> {
  if (!FOLLOW_UP_ACTIONS) return [];
  const reply = await dispatchExpecting(
    { type: "list_action_cards", meeting_id: meetingId },
    "action_cards",
  );
  return reply.data;
}

export async function listNotes(meetingId: string): Promise<NoteDto[]> {
  const reply = await dispatchExpecting({ type: "list_notes", meeting_id: meetingId }, "notes");
  return reply.data;
}

export async function listSegments(meetingId: string): Promise<SegmentDto[]> {
  const reply = await dispatchExpecting(
    { type: "list_segments", meeting_id: meetingId },
    "segments",
  );
  return reply.data;
}

/** The meeting as Markdown, ready to paste into a notes app; `options` picks the parts. */
export async function exportMarkdown(meetingId: string, options?: ExportOptionsDto): Promise<string> {
  const reply = await dispatchExpecting(
    { type: "export_markdown", meeting_id: meetingId, options },
    "markdown",
  );
  return reply.data;
}

/** One line of the PDF or DOCX file, without its bullet. */
export interface ExportLine {
  kind: "title" | "meta" | "heading" | "subheading" | "text" | "item";
  text: string;
}

/** What the PDF or DOCX file of the meeting will say. */
export function exportPreview(
  meetingId: string,
  options: ExportOptionsDto,
  format: ExportFormatDto,
): Promise<ExportLine[]> {
  return invoke<ExportLine[]>("export_preview", { meetingId, options, format });
}

/** Where the shell can save an export; it resolves the folder itself. */
export type ExportDestination = "downloads" | "last" | "choose";

/** The names of the folders behind "downloads" and "last"; null when there is none. */
export interface ExportDestinations {
  downloads: string | null;
  last: string | null;
}

export function exportDestinations(): Promise<ExportDestinations> {
  return invoke<ExportDestinations>("export_destinations");
}

/** Saves the meeting as a file at the destination: the file's name, or null if the picker is cancelled. */
export function exportToFolder(
  meetingId: string,
  options: ExportOptionsDto,
  format: ExportFormatDto,
  destination: ExportDestination,
): Promise<string | null> {
  return invoke<string | null>("export_file", { meetingId, options, format, destination });
}

/** `null` until the summary job has stored one. */
export async function getMeetingSummary(meetingId: string): Promise<MeetingSummaryDto | null> {
  const reply = await dispatchExpecting(
    { type: "meeting_summary_get", meeting_id: meetingId },
    "meeting_summary",
  );
  return reply.data;
}

/** Where the player reads a meeting's audio: the shell's own scheme, served to this window only. */
export function audioUrl(meetingId: string): string {
  return convertFileSrc(meetingId, "followgrid-audio");
}

export async function renameMeeting(meetingId: string, title: string): Promise<void> {
  await dispatchExpecting({ type: "meeting_rename", meeting_id: meetingId, title }, "meeting");
}

export async function deleteMeeting(meetingId: string): Promise<DeletionSummaryDto> {
  const reply = await dispatchExpecting(
    { type: "delete_meeting", meeting_id: meetingId },
    "meeting_deleted",
  );
  return reply.data;
}

export async function getAudioSettings(): Promise<AudioSettingsDto> {
  const reply = await dispatchExpecting({ type: "audio_settings_get" }, "audio_settings");
  return reply.data;
}

export async function setAudioSettings(
  retention: string,
  budgetGb: number | null,
): Promise<AudioSettingsDto> {
  const reply = await dispatchExpecting(
    { type: "audio_settings_set", retention, budget_gb: budgetGb },
    "audio_settings",
  );
  return reply.data;
}

export async function getAudioApps(): Promise<AudioAppsDto> {
  const reply = await dispatchExpecting({ type: "audio_apps_get" }, "audio_apps");
  return reply.data;
}

/** Chooses the app to record from the next meeting on; `null` records the whole system. */
export async function setAudioApp(app: string | null): Promise<void> {
  await dispatch({ type: "audio_app_set", app });
}

export async function getAiSettings(): Promise<AiSettingsDto> {
  const reply = await dispatchExpecting({ type: "ai_settings_get" }, "ai_settings");
  return reply.data;
}

export type AiEngines = Pick<AiSettingsDto, "speech_engine" | "summary_engine" | "summary_language">;

type Endpoint = { url: string; model: string } | null;

/** Saves the engines and each step's endpoint when given; without one the saved endpoint is kept. */
export async function setAiSettings(engines: AiEngines, summary: Endpoint, speech: Endpoint): Promise<AiSettingsDto> {
  const reply = await dispatchExpecting(
    {
      type: "ai_settings_set",
      ...engines,
      base_url: summary?.url ?? null,
      model: summary?.model ?? null,
      stt_base_url: speech?.url ?? null,
      stt_model: speech?.model ?? null,
    },
    "ai_settings",
  );
  return reply.data;
}

export async function setLocalStrict(on: boolean): Promise<AiSettingsDto> {
  const reply = await dispatchExpecting({ type: "local_strict_set", on }, "ai_settings");
  return reply.data;
}

/** The key goes to the keychain and is never sent back: the reply only says whether one is stored.
 * `transcription` picks whose provider it is for. */
export async function setAiKey(apiKey: string, transcription: boolean): Promise<AiSettingsDto> {
  const reply = await dispatchExpecting({ type: "ai_key_set", api_key: apiKey, transcription }, "ai_settings");
  return reply.data;
}

export async function clearAiKey(transcription: boolean): Promise<AiSettingsDto> {
  const reply = await dispatchExpecting({ type: "ai_key_clear", transcription }, "ai_settings");
  return reply.data;
}

/** Model ids of a step's saved endpoint, fetched with the stored key. */
export async function listAiModels(transcription: boolean): Promise<string[]> {
  return (await dispatchExpecting({ type: "ai_models_list", transcription }, "ai_models")).data;
}

/** The catalog models with their state on this computer. */
export async function listModels(): Promise<ModelDto[]> {
  return (await dispatchExpecting({ type: "models_list" }, "models")).data;
}

/** Starts the download; progress and the outcome arrive as `model_progress` events. */
export async function installModel(id: string): Promise<void> {
  await dispatchExpecting({ type: "model_install", id }, "ack");
}

/** Stops the download, keeping what was received so the next install resumes it. */
export async function cancelModel(id: string): Promise<void> {
  await dispatchExpecting({ type: "model_cancel", id }, "ack");
}

export async function deleteModel(id: string): Promise<void> {
  await dispatchExpecting({ type: "model_delete", id }, "ack");
}

export async function getPermissions(): Promise<PermissionDto[]> {
  const reply = await dispatchExpecting({ type: "permissions_get" }, "permissions");
  return reply.data;
}

export async function openPermissionSettings(kind: PermissionKindDto): Promise<void> {
  await dispatchExpecting({ type: "permission_settings_open", kind }, "ack");
}

/** Meters the microphone and the system audio together. */
export async function startAudioTest(): Promise<void> {
  await dispatchExpecting({ type: "audio_test_start", source: null }, "ack");
}

export async function stopAudioTest(): Promise<void> {
  await dispatchExpecting({ type: "audio_test_stop" }, "ack");
}

/**
 * Resolves to the function that stops listening. The listener is bound to this window's
 * label: an untargeted listener would also receive events the shell sent to other windows.
 */
export function subscribe(handler: (event: Event) => void): Promise<() => void> {
  return listen<Event>(EVENT_CHANNEL, (message) => handler(message.payload), {
    target: getCurrentWindow().label,
  });
}

/** A `followgrid://play` link the shell accepted and kept for this window. */
/** Where the popover can send the main window: a meeting, or the settings. */
export type PopoverTarget = { view: "meeting"; meeting_id: string } | { view: "settings" };

/** Where the main window goes next; only a play link asks for playback. */
export type Destination = PopoverTarget | { view: "play"; meeting_id: string; seconds: number };

/** Event the shell sends the main window when a destination is waiting. */
export const PLAY_EVENT = "followgrid-play";

/** Hands over the waiting destination, if any, and clears it. */
export function takeDestination(): Promise<Destination | null> {
  return invoke<Destination | null>("take_play_link");
}

/** Popover only: shows the main window, on a place when one is named. */
export function openMain(to?: PopoverTarget): Promise<void> {
  return invoke<void>("popover_open", { to: to ?? null });
}

/** Popover only: makes its window `height` pixels tall. */
export function fitPopover(height: number): Promise<void> {
  return invoke<void>("popover_fit", { height });
}

/** Popover only: writes the menu bar icon's menu and what the notification of a ready meeting says. */
export function setTrayMenu(labels: {
  open: string;
  panel: string;
  quit: string;
  ready: string;
}): Promise<void> {
  return invoke<void>("tray_menu", labels);
}

export function subscribePlay(handler: () => void): Promise<() => void> {
  return listen(PLAY_EVENT, () => handler(), { target: getCurrentWindow().label });
}

/** The preferences the shell keeps. `login` is null where opening at login is not supported. */
export interface General {
  login: "on" | "off" | "blocked" | null;
  notify_ready: boolean;
}

export function getGeneral(): Promise<General> {
  return invoke<General>("general_get");
}

/** Opens the app at login, or not. */
export function setLogin(on: boolean): Promise<General> {
  return invoke<General>("login_set", { on });
}

/** Notifies when a recorded meeting is transcribed, or not. */
export function setNotifyReady(on: boolean): Promise<General> {
  return invoke<General>("notify_ready_set", { on });
}

/** The global shortcut that starts or stops the capture; `active` is false when the system refused it. */
export interface ShortcutInfo {
  accelerator: string;
  active: boolean;
}

export function getShortcut(): Promise<ShortcutInfo> {
  return invoke<ShortcutInfo>("shortcut_get");
}

/** Registers and saves a new shortcut; a refused one keeps the old and rejects. */
export function setShortcut(accelerator: string): Promise<ShortcutInfo> {
  return invoke<ShortcutInfo>("shortcut_set", { accelerator });
}

/** Event the shell sends the popover when the global shortcut is pressed. */
const SHORTCUT_EVENT = "followgrid-shortcut";

export function subscribeShortcut(handler: () => void): Promise<() => void> {
  return listen(SHORTCUT_EVENT, () => handler(), { target: getCurrentWindow().label });
}

/** Shows a just-exported file in Finder or Explorer, by its name in the last export folder. */
export function revealExport(name: string): Promise<void> {
  return invoke<void>("export_reveal", { name });
}
