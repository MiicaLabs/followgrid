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
    <label class="export-option" data-slot="label">
      <span class="export-option-text">
        <span class="export-option-label">{label}</span>
        <Show when={hint}>
          <span class="text-meta text-text-secondary">{hint}</span>
        </Show>
      </span>
      <Switch checked={file.parts()[part]} disabled={disabled} onCheckedChange={(on) => file.toggle(part, on)} />
    </label>
  );

  return (
    <Dialog open={props.open} onOpenChange={(open) => !open && props.onClose()}>
      <DialogBackdrop />
      <DialogContent class={`${DIALOG} export-dialog`} initialFocus='.export-dialog [role="tab"][aria-selected="true"]'>
        <header class="export-head">
          <DialogTitle class={DIALOG_TITLE}>{t().exportDialog.title}</DialogTitle>
          <DialogClose class={ICON_BUTTON} aria-label={t().exportDialog.close}>
            <Icon name="x" />
          </DialogClose>
        </header>
        <div class="export-body">
          <div class="export-options">
            <div class="export-group">
              <span class="export-label">{t().exportDialog.format}</span>
              <Tabs value={file.format()} onValueChange={(value) => file.choose(value as ExportFormatDto)}>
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
              <span class="export-label" id="export-destination">{t().exportDialog.destination}</span>
              <Select
                labelledBy="export-destination"
                value={file.destination()}
                items={destinations()}
                onChange={(value) => file.setDestination(value as ExportDestination)}
              />
            </div>
          </div>
          <div class="export-preview-pane">
            <div class="export-preview-head">
              <span class="export-label">{t().exportDialog.preview}</span>
              <span class="export-file">
                {file.fileName()}
                <Show when={file.size()}> · {file.size()}</Show>
              </span>
            </div>
            <ExportPreview of={file} />
          </div>
        </div>
        <hr class="export-rule" />
        <footer class="export-foot">
          <p class="export-local">{t().exportDialog.local}</p>
          <Show when={file.format() === "md"}>
            <Button disabled={file.source() === null} onClick={() => void file.copy()}>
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
