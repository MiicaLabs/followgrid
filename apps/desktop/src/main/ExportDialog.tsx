import { Button } from "@ui-sdk/solid/button";
import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogTitle } from "@ui-sdk/solid/dialog";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { Switch, SwitchThumb } from "@ui-sdk/solid/switch";
import { Tabs, TabsList, TabsTab } from "@ui-sdk/solid/tabs";
import { createEffect, createMemo, createSignal, For, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import type { ExportFormatDto, ExportOptionsDto } from "@followgrid/protocol-ts";
import { Icon } from "../components/Icon";
import { Notice } from "../components/Notice";
import { durationLabel } from "../format";
import { language, t } from "../i18n";
import {
  errorMessage,
  exportDestinations,
  exportMarkdown,
  exportToFolder,
  type ExportDestination,
  type ExportDestinations,
} from "../ipc";
import { approximateWords, exportFileName, kilobytes } from "./exportName";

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

/** The switches the dialog opens with: everything but the full transcript. */
const FORMAT_NAMES: Record<ExportFormatDto, string> = { md: "Markdown", pdf: "PDF", docx: "DOCX" };

const OPENING: Record<Part, boolean> = {
  summary: true,
  notes: true,
  actions: true,
  timestamps: true,
  transcript: false,
};

export function ExportDialog(props: ExportDialogProps) {
  const [parts, setParts] = createSignal(OPENING);
  const [format, setFormat] = createSignal<ExportFormatDto>("md");
  const [destination, setDestination] = createSignal<ExportDestination>("downloads");
  const [places, setPlaces] = createSignal<ExportDestinations>({ downloads: null, last: null });
  const [preview, setPreview] = createSignal<string | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  const [busy, setBusy] = createSignal(false);

  const options = createMemo<ExportOptionsDto>(() => ({
    ...parts(),
    mark_ai: true,
    language: language(),
  }));

  // Opens with the default switches and a fresh look at the folders.
  createEffect(
    () => props.open,
    (open) => {
      if (!open) return;
      setParts(OPENING);
      setFormat("md");
      setDestination("downloads");
      setError(null);
      setPreview(null);
      exportDestinations().then(setPlaces, () => setPlaces({ downloads: null, last: null }));
    },
  );

  // The preview is the file itself; an answer that arrives after a newer request is dropped.
  let latest = 0;
  createEffect(
    () => (props.open ? { id: props.meetingId, options: options() } : null),
    (request) => {
      if (request === null) return;
      const mine = ++latest;
      exportMarkdown(request.id, request.options).then(
        (text) => {
          if (mine === latest) setPreview(text);
        },
        (failure) => {
          if (mine === latest) setError(errorMessage(failure));
        },
      );
    },
  );

  const toggle = (part: Part, on: boolean) => setParts((current) => ({ ...current, [part]: on }));

  const fileName = () => exportFileName(props.title, props.startedAtMs, format());
  // The preview is the Markdown: its size is the file's only for a Markdown export.
  const size = () => {
    const text = preview();
    return text === null || format() !== "md"
      ? ""
      : t().exportDialog.size(kilobytes(new TextEncoder().encode(text).length));
  };

  const copy = async () => {
    const text = preview();
    if (text === null) return;
    try {
      await navigator.clipboard.writeText(text);
      props.onCopied();
      props.onClose();
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  const save = async () => {
    setBusy(true);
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
    } catch (failure) {
      setError(errorMessage(failure));
    } finally {
      setBusy(false);
    }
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
          <span class="export-option-hint">{hint}</span>
        </Show>
      </span>
      <Switch checked={parts()[part]} disabled={disabled} onCheckedChange={(on) => toggle(part, on)}>
        <SwitchThumb />
      </Switch>
    </label>
  );

  return (
    <Dialog open={props.open} onOpenChange={(open) => !open && props.onClose()}>
      <DialogBackdrop />
      <DialogContent class="export-dialog">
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
              <Tabs value={format()} onValueChange={(value) => setFormat(value as ExportFormatDto)}>
                <TabsList aria-label={t().exportDialog.format}>
                  <TabsTab value="md">Markdown</TabsTab>
                  <TabsTab value="pdf">PDF</TabsTab>
                  <TabsTab value="docx">DOCX</TabsTab>
                </TabsList>
              </Tabs>
            </div>
            <div class="export-group">
              <span class="export-label">{t().exportDialog.content}</span>
              {row("summary", t().exportDialog.summary, t().exportDialog.summaryHint)}
              {row("notes", t().exportDialog.notes, t().exportDialog.notesHint)}
              {row("actions", t().exportDialog.actions)}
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
                  <Icon name="download" size={14} />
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
            <pre class="export-preview" aria-label={t().exportDialog.preview}>
              <Show when={preview()} fallback={<span class="export-loading">{t().exportDialog.loading}</span>}>
                {(text) => (
                  <For each={text().split("\n")}>
                    {(line) => <span class={line.startsWith("#") ? "export-heading" : undefined}>{line}</span>}
                  </For>
                )}
              </Show>
            </pre>
          </div>
        </div>
        <Show when={error()}>
          {(message) => <Notice role="alert">{message()}</Notice>}
        </Show>
        <hr class="export-rule" />
        <footer class="export-foot">
          <p class="export-local">
            <Icon name="shield-check" size={14} />
            {t().exportDialog.local}
          </p>
          <Button disabled={preview() === null || format() !== "md"} onClick={() => void copy()}>
            <Icon name="copy" />
            {t().exportDialog.copy}
          </Button>
          <Button data-variant="solid" disabled={busy() || preview() === null} onClick={() => void save()}>
            <Icon name="share" />
            {t().exportDialog.export}
          </Button>
        </footer>
      </DialogContent>
    </Dialog>
  );
}
