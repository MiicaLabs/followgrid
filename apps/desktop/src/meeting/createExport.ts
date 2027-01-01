import { createEffect, createMemo, createSignal } from "solid-js";
import type { ExportFormatDto, ExportOptionsDto } from "@followgrid/protocol-ts";
import { language, t } from "../i18n";
import {
  FOLLOW_UP_ACTIONS,
  errorMessage,
  exportDestinations,
  exportMarkdown,
  exportPreview,
  exportToFolder,
  type ExportDestination,
  type ExportDestinations,
  type ExportLine,
} from "../ipc";
import { store, stored } from "../storage";
import { exportFileName, kilobytes, storedFormat } from "./exportName";

interface ExportProps {
  open: boolean;
  onClose: () => void;
  meetingId: string;
  title: string;
  startedAtMs: number;
  onCopied: () => void;
  /** The file's name, the folder's display name and the format's name. */
  onSaved: (name: string, folder: string, format: string) => void;
}

export type Part = "summary" | "notes" | "actions" | "timestamps" | "transcript";

/** In the order they are offered. */
export const FORMAT_NAMES: Record<ExportFormatDto, string> = { pdf: "PDF", docx: "DOCX", md: "Markdown" };

const FORMAT_KEY = "followgrid.export-format";

const lastFormat = () => storedFormat(stored(FORMAT_KEY));

/** The Markdown source, or the lines of the page a PDF or DOCX file will hold. */
type Preview = { paged: false; text: string } | { paged: true; lines: ExportLine[] };

/** What failed, which decides the advice; the message as it came stays folded away. */
interface Failure {
  what: "preview" | "export" | "copy";
  details: string;
}

/** The switches the dialog opens with: everything but the full transcript. */
const OPENING: Record<Part, boolean> = {
  summary: true,
  notes: true,
  actions: FOLLOW_UP_ACTIONS,
  timestamps: true,
  transcript: false,
};

/** The choices of the export dialog, the preview they give, and what sends the file out. */
export function createExport(props: ExportProps) {
  const [parts, setParts] = createSignal(OPENING);
  const [format, setFormat] = createSignal<ExportFormatDto>(lastFormat());
  const [destination, setDestination] = createSignal<ExportDestination>("downloads");
  const [places, setPlaces] = createSignal<ExportDestinations>({ downloads: null, last: null });
  const [preview, setPreview] = createSignal<Preview | null>(null);
  const [failure, setFailure] = createSignal<Failure | null>(null);
  const [busy, setBusy] = createSignal(false);
  const fail = (what: Failure["what"], error: unknown) => setFailure({ what, details: errorMessage(error) });
  // Counts the tries, so that the preview can be asked for again with nothing else changed.
  const [attempt, setAttempt] = createSignal(0);

  const options = createMemo<ExportOptionsDto>(() => ({
    ...parts(),
    mark_ai: true,
    language: language(),
  }));

  // Opens with the default switches, the last format and a fresh look at the folders.
  createEffect(
    () => props.open,
    (open) => {
      if (!open) return;
      setParts(OPENING);
      setFormat(lastFormat());
      setDestination("downloads");
      setFailure(null);
      setPreview(null);
      exportDestinations().then(setPlaces, () => setPlaces({ downloads: null, last: null }));
    },
  );

  const choose = (next: ExportFormatDto) => {
    setFormat(next);
    store(FORMAT_KEY, next);
  };

  let view: HTMLElement | undefined;
  /** Set when the transcript is switched on: the next preview scrolls to it, leaving the focus alone. */
  let reveal = false;

  // An answer that arrives after a newer request is dropped.
  let latest = 0;
  createEffect(
    () => (props.open ? { id: props.meetingId, options: options(), format: format(), attempt: attempt() } : null),
    (request) => {
      if (request === null) return;
      const mine = ++latest;
      const answer: Promise<Preview> =
        request.format === "md"
          ? exportMarkdown(request.id, request.options).then((text) => ({ paged: false, text }))
          : exportPreview(request.id, request.options, request.format).then((lines) => ({ paged: true, lines }));
      answer.then(
        (next) => {
          if (mine !== latest) return;
          setPreview(next);
          setFailure(null);
          if (!reveal) return;
          reveal = false;
          // The transcript is the last part of the file, so its heading is the last one.
          // A timeout, not a frame: a hidden window gets no frames.
          setTimeout(() => {
            const head = Array.from(view?.querySelectorAll<HTMLElement>('[data-kind="heading"]') ?? []).at(-1);
            if (view && head) view.scrollTop = head.offsetTop - 12;
          });
        },
        (error) => {
          if (mine !== latest) return;
          setPreview(null);
          fail("preview", error);
        },
      );
    },
  );

  const toggle = (part: Part, on: boolean) => {
    if (part === "transcript") reveal = on;
    setParts((current) => ({ ...current, [part]: on }));
  };

  // A preview of the other kind is not shown while the new one is on its way.
  const source = () => {
    const known = preview();
    return known !== null && !known.paged && format() === "md" ? known.text : null;
  };
  const page = () => {
    const known = preview();
    return known !== null && known.paged && format() !== "md" ? known.lines : null;
  };

  const fileName = () => exportFileName(props.title, props.startedAtMs, format());
  // Only the Markdown preview is the file itself, so only it has the file's size.
  const size = () => {
    const text = source();
    return text === null ? "" : t().exportDialog.size(kilobytes(new TextEncoder().encode(text).length));
  };

  const copy = async () => {
    const text = source();
    if (text === null) return;
    setFailure(null);
    try {
      await navigator.clipboard.writeText(text);
      props.onCopied();
      props.onClose();
    } catch (error) {
      fail("copy", error);
    }
  };

  const save = async () => {
    setBusy(true);
    setFailure(null);
    try {
      const name = await exportToFolder(props.meetingId, options(), format(), destination());
      if (name !== null) {
        // The folder just written to is now the last one; Downloads keeps its translated name.
        const folder =
          destination() === "downloads"
            ? t().exportDialog.downloads
            : ((await exportDestinations().catch(() => null))?.last ?? "");
        props.onSaved(name, folder, FORMAT_NAMES[format()]);
        props.onClose();
      }
    } catch (error) {
      fail("export", error);
    } finally {
      setBusy(false);
    }
  };

  const retry = async (what: Failure["what"]) => {
    if (what === "export") await save();
    else if (what === "copy") await copy();
    else {
      setFailure(null);
      setAttempt((tries) => tries + 1);
    }
    // The button left with the error: the keyboard goes on from the preview that took its place.
    setTimeout(() => {
      if (view?.isConnected && !document.activeElement?.closest(".export-dialog button, .export-dialog [tabindex='0']")) view.focus();
    });
  };

  return {
    parts,
    toggle,
    format,
    choose,
    destination,
    setDestination,
    places,
    failure,
    busy,
    source,
    page,
    fileName,
    size,
    copy,
    save,
    retry,
    /** The preview's element: it scrolls to the transcript and takes the focus after a retry. */
    setView: (element: HTMLElement) => (view = element),
  };
}

export type Export = ReturnType<typeof createExport>;
