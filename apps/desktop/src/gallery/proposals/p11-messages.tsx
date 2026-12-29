import { Button } from "@ui-sdk/solid/button";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { Switch, SwitchThumb } from "@ui-sdk/solid/switch";
import type { JSX } from "@solidjs/web";
import { createEffect, createSignal, For, Show } from "solid-js";
import { Icon, type IconName } from "../../components/Icon";
import { Notice } from "../../components/Notice";
import { fr } from "../../locales/fr";
import type { ProposalSpec } from ".";
import { MEETING } from "./data";
import { LiveCard, Pair } from "./parts";
import "../../main/export-dialog.css";
import "./p11-messages.css";

const { problems, meeting, exportDialog: exporting } = fr;

const RAW = 'provider returned HTTP 400: {"error":{"message":"models/gemini-x is not found for API version v1beta"}}';
const FILE = `2026-12-05 ${MEETING.title}.pdf`;

/** The markup of components/Toasts.tsx, held in the page instead of the bottom of the window. */
function Toast(props: {
  type?: "error" | "warning";
  icon?: IconName;
  title: string;
  text?: string;
  details?: string;
  action?: string;
  proposed?: boolean;
  focused?: boolean;
  children?: JSX.Element;
}) {
  return (
    <div class="toasts p11-toasts">
      <div data-slot="toast" data-type={props.type} role="group" aria-label={props.title}>
        <Show when={props.icon}>
          {(icon) => (
            <span class={props.proposed && props.type === "error" ? "p11-bad" : "p11-icon"}>
              <Icon name={icon()} size={props.proposed ? 14 : 16} />
            </span>
          )}
        </Show>
        <span class="toast-text">
          <span data-slot="toast-title">{props.title}</span>
          <Show when={props.text}>
            <span data-slot="toast-description">
              <span>{props.text}</span>
              <Show when={props.details}>
                <details class="toast-details" open={!props.proposed}>
                  <summary>{problems.details}</summary>
                  <code>{props.details}</code>
                </details>
              </Show>
            </span>
          </Show>
        </span>
        <Show when={props.action}>
          <button type="button" data-slot="toast-action" data-g-state={props.focused ? "Focus" : undefined}>
            {props.action}
          </button>
        </Show>
        {props.children}
        <button type="button" class="toast-close" aria-label={meeting.closeToast}>
          <Icon name="x" size={props.proposed ? 16 : 14} />
        </button>
      </div>
    </div>
  );
}

const Note = (props: { children: string }) => <p class="prop-hint">{props.children}</p>;

const STACK = [
  [problems.captureFallback, "triangle-alert", "warning"],
  [problems.audioNotSaved, "circle-alert", "error"],
  [problems.indexing, "triangle-alert", "warning"],
] as const;

/* ---------- Export: the error ---------- */

function Destination() {
  return (
    <Select
      defaultValue={exporting.downloads}
      items={[exporting.downloads, exporting.choose].map((value) => ({ value, label: value }))}
    >
      <SelectTrigger aria-label={exporting.destination}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        <For each={[exporting.downloads, exporting.choose]}>{(value) => <SelectItem value={value}>{value}</SelectItem>}</For>
      </SelectContent>
    </Select>
  );
}

function ExportError(props: { proposed?: boolean }) {
  return (
    <div class="surface p11-dialog">
      <p class="p11-dialog-title">{exporting.title}</p>
      <div class="export-group">
        <span class="export-label">{exporting.destination}</span>
        <Destination />
      </div>
      <Show when={props.proposed} fallback={<Notice role="status">permission denied: export_file</Notice>}>
        <div class="p11-error" role="status">
          <p>
            <Icon name="circle-alert" size={14} />
            L'export a échoué. Choisissez un autre dossier, puis réessayez.
          </p>
          <details>
            <summary>{problems.details}</summary>
            <code>permission denied: export_file</code>
          </details>
        </div>
      </Show>
      <div class="p11-buttons">
        <Button data-variant="solid">
          <Show when={!props.proposed}>
            <Icon name="share" />
          </Show>
          {exporting.export}
        </Button>
      </div>
    </div>
  );
}

/* ---------- Export: turning the transcript on ---------- */

const SUMMARY_LINES = [
  "Compte rendu (généré par IA)",
  "Point d'étape avant la livraison. L'équipe confirme la date du 14 décembre.",
  "Décisions",
  "La livraison reste le 14 décembre (04:12)",
  "Le périmètre est figé vendredi (09:40)",
  "Vos notes",
  "04:12 · Décision : on garde le 14.",
];

const TRANSCRIPT = [
  "Vous : On commence par le périmètre.",
  "Les autres : D'accord, je partage l'écran.",
  "Vous : La date du 14 tient toujours ?",
  "Les autres : Oui, si on fige vendredi.",
  "Vous : Alors on fige vendredi.",
  "Les autres : Je préviens l'équipe.",
];

/** The same lines once the people have been told apart. */
const NAMED = [
  "Vous : On commence par le périmètre.",
  "Intervenant 1 : D'accord, je partage l'écran.",
  "Vous : La date du 14 tient toujours ?",
  "Intervenant 2 : Oui, si on fige vendredi.",
  "Vous : Alors on fige vendredi.",
  "Intervenant 3 : Je préviens l'équipe.",
];

function Transcript(props: { proposed?: boolean }) {
  const [on, setOn] = createSignal(true);
  let box: HTMLDivElement | undefined;
  let head: HTMLParagraphElement | undefined;
  // One frame later the new lines are laid out. The box is positioned, so offsetTop is measured inside it.
  createEffect(on, (shown) => {
    if (props.proposed && shown) requestAnimationFrame(() => box && head && (box.scrollTop = head.offsetTop - 12));
  });
  return (
    <div class="surface p11-dialog">
      <label class="export-option" data-slot="label">
        <span class="export-option-text">
          <span class="export-option-label">{exporting.transcript}</span>
          <span class="export-option-hint">{exporting.transcriptHint("42 min", "6 200")}</span>
        </span>
        <Switch checked={on()} onCheckedChange={setOn}>
          <SwitchThumb />
        </Switch>
      </label>
      <div
        class="p11-preview"
        data-fade={props.proposed ? "" : undefined}
        ref={(element) => (box = element)}
        tabindex="0"
        role="group"
        aria-label={exporting.preview}
      >
        <For each={SUMMARY_LINES}>{(line) => <p>{line}</p>}</For>
        <Show when={on()}>
          <p class="p11-preview-head" ref={(element) => (head = element)}>
            {fr.meeting.transcription}
          </p>
          <For each={props.proposed ? NAMED : TRANSCRIPT}>{(line) => <p>{line}</p>}</For>
        </Show>
      </div>
    </div>
  );
}

export const messages: ProposalSpec = {
  id: "p11-messages",
  title: "Messages",
  why: "Un message à la fois. Une réussite s'efface toute seule, une erreur reste jusqu'à ce que vous la fermiez et dit quoi faire.",
  covers: ["F18", "N2c", "N2d", "N3a", "N3b", "N3c", "N3d", "N9f"],
  Body: () => (
    <>
      <Pair
        label="Réussite : export enregistré"
        before={<Toast icon="download" title={meeting.exportedTitle("PDF")} text={`${exporting.downloads} · ${FILE}`} action={meeting.reveal} />}
        after={
          <>
            <Toast
              title={meeting.exportedTitle("PDF")}
              text={`${exporting.downloads} · ${FILE}`}
              action="Afficher dans le Finder"
              proposed
            />
            <Note>Disparaît toute seule.</Note>
          </>
        }
      />
      <Pair
        label="Copie du compte rendu"
        before={
          <div class="p11-old-copied">
            <span>{meeting.copied}</span>
            <Button data-size="sm">
              <Icon name="share" />
              {meeting.exporter}
            </Button>
          </div>
        }
        after={<Toast title="Compte rendu copié" proposed />}
      />
      <Pair
        label="Erreur avec détails et action"
        before={
          <>
            <Toast
              type="error"
              icon="circle-alert"
              title={problems.summaryModel.title}
              text={problems.summaryModel.text}
              details={RAW}
              action={problems.openAiSettings}
            />
            <Note>Disparaît après 8 secondes, même si vous lisez les détails.</Note>
          </>
        }
        after={
          <>
            <Toast
              type="error"
              icon="circle-alert"
              title={problems.summaryModel.title}
              text={problems.summaryModel.text}
              details={RAW}
              action={problems.openAiSettings}
              proposed
              focused
            />
            <Note>Reste affiché. Au clavier, F6 amène sur le message (fn + F6 sur un portable), puis Tab sur le bouton.</Note>
          </>
        }
      />
      <Pair
        label="Plusieurs messages"
        before={
          <>
            <For each={STACK}>
              {([words, icon, type]) => <Toast type={type} icon={icon} title={words.title} text={words.text} />}
            </For>
          </>
        }
        after={
          <>
            <Toast type="error" icon="circle-alert" title={problems.audioNotSaved.title} text={problems.audioNotSaved.text} proposed>
              <button type="button" data-slot="toast-action" aria-label="+2, voir les autres messages">
                +2
              </button>
            </Toast>
            <Note>« +2 » déplie les deux autres. L'alerte de silence n'est plus un message : elle reste avec l'enregistrement.</Note>
          </>
        }
      />
      <Pair
        label="Alerte pendant l'enregistrement"
        before={<Toast type="warning" icon="triangle-alert" title={problems.captureFallback.title} text={problems.captureFallback.text} />}
        after={
          <div class="p11-live">
            <LiveCard time="12:04" warning={fr.warnings.captureFallback} />
          </div>
        }
      />
      <Pair label="Échec d'un export" before={<ExportError />} after={<ExportError proposed />} />
      <Pair
        label="Aperçu de l'export quand on ajoute la transcription (essayez l'interrupteur dans « Après »)"
        before={<Transcript />}
        after={<Transcript proposed />}
      />
    </>
  ),
};
