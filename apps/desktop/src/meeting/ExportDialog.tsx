import { Button } from "@ui-sdk/solid/button";
import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogTitle } from "@ui-sdk/solid/dialog";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { Switch, SwitchThumb } from "@ui-sdk/solid/switch";
import { Tabs, TabsList, TabsTab } from "@ui-sdk/solid/tabs";
import { createEffect, createMemo, createSignal, For, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import type { ExportFormatDto, ExportOptionsDto } from "@followgrid/protocol-ts";
import { Icon } from "../components/Icon";
import { durationLabel } from "../rules/format";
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
import { approximateWords, exportFileName, kilobytes, storedFormat } from "./exportName";

interface ExportDialogProps {
  open: boolean;
  onClose: () => void;
  meetingId: string;
  title: string;
  startedAtMs: number;
  /** Length of the recording, for the transcript line. */
  durationMs: number;
  /** Words in the stored transcript; 0 when there is none. */
  transcriptWords: number;
  onCopied: () => void;
  /** The file's name, the folder's display name and the format's name. */
  onSaved: (name: string, folder: string, format: string) => void;
}

type Part = "summary" | "notes" | "actions" | "timestamps" | "transcript";

/** In the order they are offered. */
const FORMAT_NAMES: Record<ExportFormatDto, string> = { pdf: "PDF", docx: "DOCX", md: "Markdown" };

const FORMAT_KEY = "followgrid.export-format";

function lastFormat(): ExportFormatDto {
  try {
    return storedFormat(localStorage.getItem(FORMAT_KEY));
  } catch {
    return "pdf";
  }
}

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

export function ExportDialog(props: ExportDialogProps) {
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
    try {
      localStorage.setItem(FORMAT_KEY, next);
    } catch {
      // Without storage the next export opens on PDF.
    }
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

  const destinations = () => {
    const known = places();
    const items = [{ value: "downloads", label: t().exportDialog.downloads }];
    if (known.last !== null) items.push({ value: "last", label: t().exportDialog.lastFolder(known.last) });
    items.push({ value: "choose", label: t().exportDialog.choose });
    return items;
  };

  const row = (part: Part, label: string, hint?: string, disabled = false): JSX.Element => (
    <label class="export-option" data-slot="label">
      <span class="export-option-text">
        <span class="export-option-label">{label}</span>
        <Show when={hint}>
          <span class="hint">{hint}</span>
        </Show>
      </span>
      <Switch checked={parts()[part]} disabled={disabled} onCheckedChange={(on) => toggle(part, on)}>
        <SwitchThumb />
      </Switch>
    </label>
  );

  const loading = () => <span class="export-loading">{t().exportDialog.loading}</span>;

  return (
    <Dialog open={props.open} onOpenChange={(open) => !open && props.onClose()}>
      <DialogBackdrop />
      <DialogContent class="export-dialog" initialFocus='.export-dialog [role="tab"][aria-selected="true"]'>
        <header class="export-head">
          <DialogTitle>{t().exportDialog.title}</DialogTitle>
          <DialogClose class="icon-button" aria-label={t().exportDialog.close}>
            <Icon name="x" />
          </DialogClose>
        </header>
        <div class="export-body">
          <div class="export-options">
            <div class="export-group">
              <span class="export-label">{t().exportDialog.format}</span>
              <Tabs value={format()} onValueChange={(value) => choose(value as ExportFormatDto)}>
                <TabsList aria-label={t().exportDialog.format}>
                  <For each={Object.entries(FORMAT_NAMES)}>{([value, name]) => <TabsTab value={value}>{name}</TabsTab>}</For>
                </TabsList>
              </Tabs>
            </div>
            <div class="export-group">
              <span class="export-label">{t().exportDialog.content}</span>
              {row("summary", t().exportDialog.summary, t().exportDialog.summaryHint)}
              {row("notes", t().exportDialog.notes, t().exportDialog.notesHint)}
              <Show when={FOLLOW_UP_ACTIONS}>{row("actions", t().exportDialog.actions)}</Show>
              {row("timestamps", t().exportDialog.timestamps, t().exportDialog.timestampsHint)}
              {row(
                "transcript",
                t().exportDialog.transcript,
                props.transcriptWords > 0
                  ? t().exportDialog.transcriptHint(
                      durationLabel(props.durationMs),
                      approximateWords(props.transcriptWords).toLocaleString(language()),
                    )
                  : t().exportDialog.noTranscript,
                props.transcriptWords === 0,
              )}
            </div>
            <div class="export-group">
              <span class="export-label">{t().exportDialog.destination}</span>
              <Select
                value={destination()}
                items={destinations()}
                onValueChange={(value) => value !== null && setDestination(value as ExportDestination)}
              >
                <SelectTrigger>
                  <SelectValue />
                </SelectTrigger>
                <SelectContent>
                  <For each={destinations()}>{(item) => <SelectItem value={item.value}>{item.label}</SelectItem>}</For>
                </SelectContent>
              </Select>
            </div>
          </div>
          <div class="export-preview-pane">
            <div class="export-preview-head">
              <span class="export-label">{t().exportDialog.preview}</span>
              <span class="export-file">
                {fileName()}
                <Show when={size()}> · {size()}</Show>
              </span>
            </div>
            {/* A failure takes the preview's place: the options keep their room. */}
            <Show
              when={failure()}
              fallback={
                <div class="export-sheet" data-paged={format() === "md" ? undefined : ""}>
                  <Show
                    when={format() === "md"}
                    fallback={
                      <div
                        class="export-preview"
                        role="group"
                        tabindex="0"
                        aria-label={t().exportDialog.preview}
                        ref={(element) => (view = element)}
                      >
                        <Show when={page()} fallback={loading()}>
                          {(lines) => <For each={lines()}>{(line) => <p data-kind={line.kind}>{line.text}</p>}</For>}
                        </Show>
                      </div>
                    }
                  >
                    <pre
                      class="export-preview"
                      role="group"
                      tabindex="0"
                      aria-label={t().exportDialog.preview}
                      ref={(element) => (view = element)}
                    >
                      <Show when={source()} fallback={loading()}>
                        {(text) => (
                          <For each={text().split("\n")}>
                            {(line) => (
                              <span
                                class={line.startsWith("#") ? "export-heading" : undefined}
                                data-kind={line.startsWith("## ") ? "heading" : undefined}
                              >
                                {line}
                              </span>
                            )}
                          </For>
                        )}
                      </Show>
                    </pre>
                  </Show>
                </div>
              }
            >
              {(failed) => (
                <div class="export-sheet">
                  <div class="export-failure" role="alert">
                    <Icon name="octagon-alert" size={18} />
                    <div>
                      <p class="export-failure-title">{t().exportDialog.failures[failed().what].title}</p>
                      <p>{t().exportDialog.failures[failed().what].text}</p>
                      <Button data-size="sm" disabled={busy()} onClick={() => void retry(failed().what)}>
                        {t().popover.retry}
                      </Button>
                      <details>
                        <summary>{t().problems.details}</summary>
                        <code>{failed().details}</code>
                      </details>
                    </div>
                  </div>
                </div>
              )}
            </Show>
          </div>
        </div>
        <hr class="export-rule" />
        <footer class="export-foot">
          <p class="export-local">{t().exportDialog.local}</p>
          <Show when={format() === "md"}>
            <Button disabled={source() === null} onClick={() => void copy()}>
              {t().exportDialog.copy}
            </Button>
          </Show>
          <Button
            data-variant="solid"
            disabled={busy() || (source() === null && page() === null)}
            onClick={() => void save()}
          >
            {t().exportDialog.export}
          </Button>
        </footer>
      </DialogContent>
    </Dialog>
  );
}
