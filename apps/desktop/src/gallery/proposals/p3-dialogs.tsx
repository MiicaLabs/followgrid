import { Button } from "@ui-sdk/solid/button";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { Switch, SwitchThumb } from "@ui-sdk/solid/switch";
import { Tabs, TabsList, TabsTab } from "@ui-sdk/solid/tabs";
import type { JSX } from "@solidjs/web";
import type { ExportFormatDto } from "@followgrid/protocol-ts";
import { createSignal, For, Show } from "solid-js";
import { Icon } from "../../components/Icon";
import { fr } from "../../locales/fr";
import { exportFileName } from "../../main/exportName";
import { Summary } from "../../main/Summary";
import type { ProposalSpec } from ".";
import { MEETING, READY, SUMMARY } from "./data";
import { Pair } from "./parts";
import "./p3-dialogs.css";

const nothing = () => undefined;
const words = fr.exportDialog;

/** A meeting page with its veil and one dialog, all inside the block. */
function Stage(props: { tall?: boolean; children: JSX.Element }) {
  return (
    <div class="prop-stage" data-tall={props.tall ? "" : undefined}>
      <div class="prop-page" inert>
        <p class="meeting-meta">{MEETING.meta}</p>
        <p class="prop-page-title">{MEETING.title}</p>
        <Summary summary={SUMMARY} meeting={READY} settings={null} onSeek={nothing} onOpenSettings={nothing} onSummarize={nothing} />
        <p>Vos notes : on garde le 14. Je confirme à Claire ce soir. Marc doute sur l'export PDF, à voir avant jeudi.</p>
      </div>
      <div class="prop-veil" aria-hidden="true" />
      {props.children}
    </div>
  );
}

/** The markup of main/DeleteDialog.tsx, held still in the stage instead of the top layer. */
function Delete(props: { proposed?: boolean }) {
  return (
    <div data-slot="alert-dialog-content" class="delete-dialog" role="group" aria-label={`Dialogue : ${fr.meeting.deleteTitle}`}>
      <h2 data-slot="alert-dialog-title">{fr.meeting.deleteTitle}</h2>
      <p data-slot="alert-dialog-description">{fr.meeting.deleteDescription(MEETING.title)}</p>
      <ul class="delete-list">
        <li>
          <Show when={!props.proposed}>
            <Icon name="audio-lines" size={14} />
          </Show>
          {fr.meeting.deleteAudioFor("42 min")}
        </li>
        <li>
          <Show when={!props.proposed}>
            <Icon name="list" size={14} />
          </Show>
          {fr.meeting.deleteTranscript}
        </li>
        <li>
          <Show when={!props.proposed}>
            <Icon name="pencil" size={14} />
          </Show>
          {fr.meeting.deleteNotes(2)}
        </li>
      </ul>
      <div class="dialog-buttons">
        <Show
          when={props.proposed}
          fallback={
            <>
              <button type="button" data-slot="alert-dialog-close">
                {fr.meeting.cancel}
              </button>
              <button type="button" data-slot="alert-dialog-close">
                <Icon name="trash-2" />
                {fr.meeting.deleteConfirm}
              </button>
            </>
          }
        >
          <Button>{fr.meeting.cancel}</Button>
          <Button data-variant="destructive">
            {fr.meeting.deleteConfirm}
          </Button>
        </Show>
      </div>
    </div>
  );
}

const MARKDOWN = `# Point projet — Atelier Nord

2026-12-05 · 42 min

## Compte rendu (généré par IA)

Point d'étape avant la livraison. L'équipe confirme la date du 14 décembre.

### Décisions

- La livraison reste le 14 décembre [04:12]
- Le périmètre est figé vendredi [09:40]

## Vos notes

- [04:12] Décision : on garde le 14.

## Actions validées

- [x] Tâche : préparer l'export des notes`;

/** The PDF and DOCX files as pages: headings and lists, without the Markdown signs. */
function Page() {
  return (
    <div class="prop-paper" role="group" aria-label={words.preview}>
      <p class="prop-paper-title">{MEETING.title}</p>
      <p class="prop-paper-meta">5 décembre 2026 · 42 min · 4 personnes</p>
      <p class="prop-paper-head">Compte rendu (généré par IA)</p>
      <p>Point d'étape avant la livraison. L'équipe confirme la date du 14 décembre.</p>
      <p class="prop-paper-head">Décisions</p>
      <ul>
        <li>La livraison reste le 14 décembre (04:12)</li>
        <li>Le périmètre est figé vendredi (09:40)</li>
      </ul>
      <p class="prop-paper-head">Vos notes</p>
      <ul>
        <li>04:12 · Décision : on garde le 14.</li>
      </ul>
      <p class="prop-paper-head">Actions validées</p>
      <ul>
        <li>Tâche : préparer l'export des notes</li>
      </ul>
    </div>
  );
}

const DESTINATIONS = [
  { value: "downloads", label: words.downloads },
  { value: "choose", label: words.choose },
];

const NAMES: Record<ExportFormatDto, string> = { md: "Markdown", pdf: "PDF", docx: "DOCX" };

const ROWS: [label: string, hint: string, on: boolean][] = [
  [words.summary, words.summaryHint, true],
  [words.notes, words.notesHint, true],
  [words.actions, "", true],
  [words.timestamps, words.timestampsHint, true],
  [words.transcript, words.transcriptHint("42 min", "6 200"), false],
];

/** The markup of main/ExportDialog.tsx; `proposed` changes the format order, the preview and Copier. */
function Export(props: { proposed?: boolean }) {
  const formats: ExportFormatDto[] = props.proposed ? ["pdf", "docx", "md"] : ["md", "pdf", "docx"];
  const [format, setFormat] = createSignal<ExportFormatDto>(formats[0]!);
  const markdown = () => format() === "md";
  return (
    <div data-slot="dialog-content" class="export-dialog" role="group" aria-label={`Dialogue : ${words.title}`}>
      <header class="export-head">
        <h2 data-slot="dialog-title">{words.title}</h2>
        <button type="button" data-slot="dialog-close" class="icon-button" aria-label={words.close}>
          <Icon name="x" />
        </button>
      </header>
      <div class="export-body">
        <div class="export-options">
          <div class="export-group">
            <span class="export-label">{words.format}</span>
            <Tabs value={format()} onValueChange={(value) => setFormat(value as ExportFormatDto)}>
              <TabsList aria-label={words.format}>
                <For each={formats}>{(value) => <TabsTab value={value}>{NAMES[value]}</TabsTab>}</For>
              </TabsList>
            </Tabs>
          </div>
          <div class="export-group">
            <span class="export-label">{words.content}</span>
            <For each={ROWS}>
              {([label, hint, on]) => (
                <label class="export-option" data-slot="label">
                  <span class="export-option-text">
                    <span class="export-option-label">{label}</span>
                    <Show when={hint}>
                      <span class="export-option-hint">
                        {hint}
                        {props.proposed && label === words.transcript ? " · 4 personnes" : ""}
                      </span>
                    </Show>
                  </span>
                  <Switch defaultChecked={on}>
                    <SwitchThumb />
                  </Switch>
                </label>
              )}
            </For>
          </div>
          <div class="export-group">
            <span class="export-label">{words.destination}</span>
            <Select defaultValue="downloads" items={DESTINATIONS}>
              <SelectTrigger aria-label={words.destination}>
                <Show when={!props.proposed}>
                  <Icon name="download" size={14} />
                </Show>
                <SelectValue />
              </SelectTrigger>
              <SelectContent>
                <For each={DESTINATIONS}>{(item) => <SelectItem value={item.value}>{item.label}</SelectItem>}</For>
              </SelectContent>
            </Select>
          </div>
        </div>
        <div class="export-preview-pane">
          <div class="export-preview-head">
            <span class="export-label">{words.preview}</span>
            <span class="export-file">
              {exportFileName(MEETING.title, Date.UTC(2026, 11, 5), format())}
              <Show when={markdown()}> · {words.size(1)}</Show>
            </span>
          </div>
          <Show when={props.proposed && !markdown()} fallback={
            <pre class="export-preview" tabindex="0" aria-label={words.preview}>
              <For each={(props.proposed ? MARKDOWN.replace("42 min", "42 min · 4 personnes") : MARKDOWN).split("\n")}>
                {(line) => <span class={line.startsWith("#") ? "export-heading" : undefined}>{line}</span>}
              </For>
            </pre>
          }>
            <Page />
          </Show>
        </div>
      </div>
      <hr class="export-rule" />
      <footer class="export-foot">
        <p class="export-local">
          <Show when={!props.proposed}>
            <Icon name="shield-check" size={14} />
          </Show>
          {words.local}
        </p>
        <Show when={!props.proposed || markdown()}>
          <Button disabled={!markdown()}>
            <Show when={!props.proposed}>
              <Icon name="copy" />
            </Show>
            {words.copy}
          </Button>
        </Show>
        <Button data-variant="solid">
          <Show when={!props.proposed}>
            <Icon name="share" />
          </Show>
          {words.export}
        </Button>
      </footer>
    </div>
  );
}

export const dialogs: ProposalSpec = {
  id: "p3-dialogues",
  title: "Voile clair et dialogues",
  why: "Le voile devient blanc et les dialogues opaques : la page reste calme derrière, sans texte qui transparaît. L'export propose le PDF d'abord, avec un aperçu de la page.",
  covers: ["O4", "F20", "F6", "N2"],
  Body: () => (
    <>
      <div class="prop-old">
        <Pair
          label="Supprimer une réunion"
          before={
            <Stage>
              <Delete />
            </Stage>
          }
          after={
            <Stage>
              <Delete proposed />
            </Stage>
          }
        />
      </div>
      <div class="prop-old">
        <Pair
          label="Exporter (changez de format dans « Après » : PDF, DOCX, Markdown)"
          stack
          before={
            <Stage tall>
              <Export />
            </Stage>
          }
          after={
            <Stage tall>
              <Export proposed />
            </Stage>
          }
        />
      </div>
    </>
  ),
};
