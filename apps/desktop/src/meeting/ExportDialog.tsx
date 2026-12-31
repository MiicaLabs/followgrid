import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogTitle } from "@ui-sdk/solid/dialog";
import { For, Show } from "solid-js";
import type { JSX } from "@solidjs/web";
import type { ExportFormatDto } from "@followgrid/protocol-ts";
import { Button, ICON_BUTTON } from "../components/Button";
import { DIALOG, DIALOG_TITLE } from "../components/dialog";
import { Select } from "../components/Select";
import { Switch } from "../components/Switch";
import { Tabs, TabsList, TabsTab } from "../components/Tabs";
import { Icon } from "../components/Icon";
import { durationLabel } from "../rules/format";
import { language, t } from "../i18n";
import { FOLLOW_UP_ACTIONS, type ExportDestination } from "../ipc";
import { createExport, FORMAT_NAMES, type Part } from "./createExport";
import { approximateWords } from "./exportName";
import { ExportPreview } from "./ExportPreview";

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

export function ExportDialog(props: ExportDialogProps) {
  const file = createExport(props);

  const destinations = () => {
    const known = file.places();
    const items = [{ value: "downloads", label: t().exportDialog.downloads }];
    if (known.last !== null) items.push({ value: "last", label: t().exportDialog.lastFolder(known.last) });
    items.push({ value: "choose", label: t().exportDialog.choose });
    return items;
  };

  const row = (part: Part, label: string, hint?: string, disabled = false): JSX.Element => (
    <label class="flex items-center justify-between gap-3 py-2.25" data-slot="label">
      <span class="min-w-0">
        <span class="block text-label">{label}</span>
        <Show when={hint}>
          <span class="text-meta text-text-muted">{hint}</span>
        </Show>
      </span>
      <Switch checked={file.parts()[part]} disabled={disabled} onCheckedChange={(on) => file.toggle(part, on)} />
    </label>
  );

  return (
    <Dialog open={props.open} onOpenChange={(open) => !open && props.onClose()}>
      <DialogBackdrop />
      <DialogContent
        class={`${DIALOG} export-dialog flex max-h-[calc(100dvh-48px)] w-[min(900px,calc(100vw-48px))] max-w-none flex-col gap-4.5 overflow-hidden p-7`}
        initialFocus='.export-dialog [role="tab"][aria-selected="true"]'
      >
        <header class="flex items-center justify-between gap-2">
          <DialogTitle class={DIALOG_TITLE}>{t().exportDialog.title}</DialogTitle>
          <DialogClose class={ICON_BUTTON} aria-label={t().exportDialog.close}>
            <Icon name="x" size={18} />
          </DialogClose>
        </header>
        <div class="grid min-h-0 grid-cols-[290px_minmax(0,1fr)] gap-7">
          {/* The switches scroll when the height runs short, so the folder and the buttons stay in reach. */}
          <div class="flex min-h-0 flex-col gap-3.5">
            <Tabs class="flex-none" value={file.format()} onValueChange={(value) => file.choose(value as ExportFormatDto)}>
              <TabsList aria-label={t().exportDialog.format}>
                <For each={Object.entries(FORMAT_NAMES)}>{([value, name]) => <TabsTab value={value}>{name}</TabsTab>}</For>
              </TabsList>
            </Tabs>
            {/* The inner space is for the focus line, which the scroll box would cut. */}
            <div class="-mx-1 min-h-0 overflow-y-auto px-1" role="group" aria-label={t().exportDialog.content}>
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
            <div class="grid flex-none">
              <Select
                label={t().exportDialog.destination}
                value={file.destination()}
                items={destinations()}
                onChange={(value) => file.setDestination(value as ExportDestination)}
              />
            </div>
          </div>
          <div class="flex min-h-0 flex-col gap-2">
            <p class="truncate text-meta text-text-muted">
              {file.fileName()}
              <Show when={file.size()}> · {file.size()}</Show>
            </p>
            <ExportPreview of={file} />
          </div>
        </div>
        <footer class="flex items-center gap-2">
          <p class="flex-1 text-meta text-text-muted">{t().exportDialog.local}</p>
          <Show when={file.format() === "md"}>
            <Button variant="ghost" disabled={file.source() === null} onClick={() => void file.copy()}>
              {t().exportDialog.copy}
            </Button>
          </Show>
          <Button
            variant="solid"
            disabled={file.busy() || (file.source() === null && file.page() === null)}
            onClick={() => void file.save()}
          >
            {t().exportDialog.export}
          </Button>
        </footer>
      </DialogContent>
    </Dialog>
  );
}
