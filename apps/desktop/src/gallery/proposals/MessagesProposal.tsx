import { Button } from "@ui-sdk/solid/button";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { Switch, SwitchThumb } from "@ui-sdk/solid/switch";
import type { JSX } from "@solidjs/web";
import { createEffect, createSignal, For, onCleanup, Show } from "solid-js";
import octagonAlert from "lucide-static/icons/octagon-alert.svg?raw";
import { Icon, type IconName } from "../Icon";
import { fr } from "../../locales/fr";
import { DownloadBar } from "../../main/Models";
import { PlayerBar } from "../../main/PlayerBar";
import type { ProposalSpec } from ".";
import { was } from "./before-strings";
import { DURATION, MEETING, NOT_HEARD, NOTES } from "./data";
import { LiveCard, MeetingPage, Notes, Pair, Win } from "./parts";
import "../../main/export-dialog.css";
import "../../main/model-suggestion.css";
import "./before-toast.css";
import "./messages-proposal.css";

const { problems, meeting, exportDialog: exporting } = fr;

const RAW = 'provider returned HTTP 400: {"error":{"message":"models/gemini-x is not found for API version v1beta"}}';
const FILE = `2026-12-05 ${MEETING.title}.pdf`;
const DENIED = "permission denied: export_file";

/* ---------- Today: the markup of components/Toasts.tsx, held in the page ---------- */

function OldToast(props: {
  type?: "error" | "warning";
  icon: IconName;
  title: string;
  text: string;
  details?: string;
  open?: boolean;
  action?: string;
}) {
  return (
    <div class="toasts prop-messages-toasts">
      <div data-slot="toast" data-type={props.type} role="group" aria-label={props.title}>
        <Icon name={props.icon} />
        <span class="toast-text">
          <span data-slot="toast-title">{props.title}</span>
          <span data-slot="toast-description">
            <span>{props.text}</span>
            <Show when={props.details}>
              <details class="toast-details" open={props.open}>
                <summary>{problems.details}</summary>
                <code>{props.details}</code>
              </details>
            </Show>
          </span>
        </span>
        <Show when={props.action}>
          <button type="button" data-slot="toast-action">
            {props.action}
          </button>
        </Show>
        <button type="button" class="toast-close" aria-label={meeting.closeToast}>
          <Icon name="x" size={14} />
        </button>
      </div>
    </div>
  );
}

/* ---------- Proposed: one message for every state ---------- */

type State = "info" | "success" | "progress" | "warning" | "error";

const STATE_NAMES: Record<State, string> = {
  info: "Information",
  success: "Réussite",
  progress: "En cours",
  warning: "À vérifier",
  error: "Erreur",
};

/** One silhouette per state, so colour is never the only difference. */
const GLYPHS: Record<State, () => JSX.Element> = {
  info: () => <Icon name="info" size={18} />,
  success: () => <Icon name="check" size={18} />,
  progress: () => <Icon name="loader-circle" size={18} />,
  warning: () => <Icon name="triangle-alert" size={18} />,
  error: () => <span class="icon prop-messages-octagon" aria-hidden="true" innerHTML={octagonAlert} />,
};

interface MessageProps {
  state: State;
  title: string;
  text: string;
  /** Only when the app knows how far it is. */
  percent?: number;
  details?: string;
  open?: boolean;
  action?: string;
  onAction?: () => void;
  /** Draws the keyboard focus on the action. */
  focused?: boolean;
  children?: JSX.Element;
}

function Message(props: MessageProps) {
  return (
    <div class="prop-messages-card" data-state={props.state} role="group" aria-label={`${STATE_NAMES[props.state]} : ${props.title}`}>
      <span class="prop-messages-mark">{GLYPHS[props.state]()}</span>
      <div class="prop-messages-body">
        <p class="prop-messages-title">{props.title}</p>
        <p class="prop-messages-text">{props.text}</p>
        <Show when={props.percent !== undefined}>
          <DownloadBar percent={props.percent!} label={props.title} />
        </Show>
        <Show when={props.details}>
          <details open={props.open}>
            <summary>{problems.details}</summary>
            <code>{props.details}</code>
          </details>
        </Show>
        <Show when={props.action}>
          <Button data-size="sm" data-g-state={props.focused ? "Focus" : undefined} onClick={() => props.onAction?.()}>
            {props.action}
          </Button>
        </Show>
      </div>
      <button type="button" class="icon-button prop-messages-close" aria-label={meeting.closeToast}>
        <Icon name="x" />
      </button>
      {props.children}
    </div>
  );
}

const Note = (props: { children: string }) => <p class="prop-hint">{props.children}</p>;

const EXPORTED: MessageProps = {
  state: "success",
  title: meeting.exportedTitle("PDF"),
  text: `Dans ${exporting.downloads} : ${FILE}`,
  action: "Afficher dans le Finder",
};
const INDEXING: MessageProps = {
  state: "info",
  title: problems.indexing.title,
  text: "Rien à faire : cette réunion reste trouvable par ses mots exacts.",
};
const NO_MODEL: MessageProps = {
  state: "warning",
  title: problems.noSttProvider.title,
  text: "La réunion est enregistrée ; installez un modèle pour la transcrire.",
  action: problems.openAiSettings,
};
const NO_SUMMARY: MessageProps = {
  state: "error",
  title: problems.summaryModel.title,
  text: "Le fournisseur a refusé la demande : choisissez un autre modèle, puis régénérez.",
  details: RAW,
  action: problems.openAiSettings,
};
const DOWNLOADING: MessageProps = {
  state: "progress",
  title: "Téléchargement de la transcription",
  text: "281 Mo sur 673 Mo, environ 2 min.",
  percent: 42,
  action: fr.models.cancel,
};
const VERIFYING: MessageProps = {
  state: "progress",
  title: "Vérification du fichier",
  text: "Rien à faire, la transcription sera prête juste après.",
};
const READY: MessageProps = {
  state: "success",
  title: "Transcription prête",
  text: "Vos prochaines réunions seront transcrites sur cet ordinateur.",
};
const FAILED: MessageProps = {
  state: "error",
  title: "Le téléchargement a échoué",
  text: "Vérifiez votre connexion internet, puis réessayez.",
  action: "Réessayer",
};

/* ---------- 1. Every state ---------- */

const OVERVIEW: { name: string; when: string; stays: string; message: MessageProps }[] = [
  { name: "Information", when: "quelque chose à savoir, rien à faire", stays: "8 secondes", message: INDEXING },
  { name: "Réussite", when: "ce que vous avez demandé est fait", stays: "5 secondes", message: EXPORTED },
  { name: "En cours, avancement connu", when: "téléchargement d'un modèle", stays: "jusqu'à la fin", message: DOWNLOADING },
  { name: "En cours, durée inconnue", when: "le fichier reçu est vérifié", stays: "jusqu'à la fin", message: VERIFYING },
  { name: "À vérifier", when: "c'est enregistré, mais il manque quelque chose", stays: "jusqu'à fermeture ou correction", message: NO_MODEL },
  { name: "Erreur", when: "ce qui était attendu n'a pas pu se faire", stays: "jusqu'à fermeture ou correction", message: NO_SUMMARY },
];

function Overview() {
  return (
    <div class="prop-case">
      <h4>Tous les états</h4>
      <div class="prop-after prop-messages-grid">
        <For each={OVERVIEW}>
          {(entry) => (
            <div class="prop-messages-cell">
              <p class="prop-messages-state">{entry.name}</p>
              <p class="prop-hint">
                Quand : {entry.when}. Reste : {entry.stays}.
              </p>
              <Message {...entry.message} />
            </div>
          )}
        </For>
      </div>
      <ul class="prop-messages-rules">
        <li>Un seul bouton au plus. « Annuler » n'est proposé que pour un téléchargement : supprimer une réunion et écarter une action sont définitifs.</li>
        <li>La durée d'une réussite ou d'une information est suspendue au survol, au focus et quand la fenêtre est en arrière-plan.</li>
        <li>Lecteur d'écran : une erreur est annoncée tout de suite, les autres états à la première pause.</li>
        <li>Clavier : F6 (fn + F6 sur un portable) va aux messages, Tab passe au bouton puis à la croix, Échap ferme, F6 revient.</li>
      </ul>
    </div>
  );
}

/* ---------- 3. One operation in one message ---------- */

type Step = "download" | "verify" | "ready" | "failed";

const STEPS: Record<Step, MessageProps> = { download: DOWNLOADING, verify: VERIFYING, ready: READY, failed: FAILED };

function Replay() {
  const [step, setStep] = createSignal<Step>("ready");
  const [percent, setPercent] = createSignal(0);
  // The first paint does not move; only a replay does.
  const [played, setPlayed] = createSignal(false);
  let timer: ReturnType<typeof setInterval> | undefined;
  onCleanup(() => clearInterval(timer));
  // 100 ms ticks: 2.5 s of download, then 1.2 s of checking. A failure stops the download on the way.
  const play = (fails: boolean) => {
    clearInterval(timer);
    let tick = 0;
    setPercent(0);
    setStep("download");
    setPlayed(true);
    timer = setInterval(() => {
      tick += 1;
      if (fails && tick === 11) setStep("failed");
      else if (tick < 25) setPercent(tick * 4);
      else if (tick === 25) setStep("verify");
      else if (tick === 37) setStep("ready");
      if (tick === 37 || (fails && tick === 11)) clearInterval(timer);
    }, 100);
  };
  return (
    <div class="prop-case">
      <h4>Une opération, un seul message du début à la fin</h4>
      <div class="prop-after prop-messages-replay" data-played={played() ? "" : undefined}>
        <div class="prop-messages-row">
          <Button data-size="sm" onClick={() => play(false)}>
            Rejouer
          </Button>
          <Button data-size="sm" onClick={() => play(true)}>
            Rejouer avec un échec
          </Button>
        </div>
        <Show when={step()} keyed>
          {(current) => (
            <Message
              {...STEPS[current]}
              percent={current === "download" ? percent() : undefined}
              text={current === "download" ? `${Math.round(percent() * 6.73)} Mo sur 673 Mo.` : STEPS[current].text}
              onAction={current === "failed" ? () => play(false) : undefined}
            />
          )}
        </Show>
        <p class="prop-messages-sr" aria-live="polite">
          {STEPS[step()].title}
        </p>
      </div>
      <Note>La croix masque le message et le téléchargement continue. « Annuler » l'arrête et garde les fichiers reçus.</Note>
    </div>
  );
}

/* ---------- 4. Several at once ---------- */

const OTHERS: MessageProps[] = [NO_MODEL, EXPORTED, INDEXING];

function Stack() {
  const [open, setOpen] = createSignal(false);
  return (
    <div class="prop-case">
      <h4>Plusieurs messages à la fois</h4>
      <div class="prop-after prop-messages-stack">
        <Message {...NO_SUMMARY}>
          <button
            type="button"
            class="prop-messages-more"
            aria-expanded={open() ? "true" : "false"}
            aria-controls="prop-messages-others"
            onClick={() => setOpen(!open())}
          >
            {open() ? "Réduire" : `${OTHERS.length} autres messages`}
          </button>
        </Message>
        <div id="prop-messages-others" class="prop-messages-stack">
          <Show when={open()}>
            <For each={OTHERS}>{(message) => <Message {...message} />}</For>
          </Show>
        </div>
      </div>
      <Note>Le plus important est devant : erreur, puis à vérifier, en cours, réussite, information.</Note>
    </div>
  );
}

/* ---------- 5. In the window ---------- */

const nothing = () => undefined;

function Place(props: { width: number; recording?: boolean; label: string }) {
  return (
    <div class="prop-messages-placed">
      <p class="prop-hint">
        {props.width} px, {props.label}
      </p>
      <div class="prop-after">
        <Win
          width={props.width}
          height={520}
          proposed
          label={`Place des messages, ${props.label}`}
          card={props.recording ? <LiveCard time="12:04" warning={NOT_HEARD.call} /> : undefined}
        >
          <MeetingPage bare={props.recording}>
            <Notes notes={NOTES} />
          </MeetingPage>
          <Show when={!props.recording}>
            <PlayerBar
              os="macos"
              playable
              playing={false}
              playedMs={252_000}
              durationMs={DURATION}
              rate={1}
              onToggle={nothing}
              onBack={nothing}
              onRate={nothing}
              onSeek={nothing}
            />
          </Show>
          <div class="prop-messages-corner" data-player={props.recording ? undefined : ""}>
            <Message {...(props.recording ? READY : EXPORTED)} />
          </div>
        </Win>
      </div>
    </div>
  );
}

/* ---------- 6. The system notification ---------- */

function SystemNotification() {
  return (
    <div class="prop-case">
      <h4>Notification de macOS (maquette : c'est le système qui la dessine)</h4>
      <div class="prop-messages-system" role="group" aria-label="Maquette de la notification système">
        <span class="brand-mark" aria-hidden="true">
          <Icon name="audio-lines" size={15} />
        </span>
        <div>
          <p>
            <strong>Followgrid</strong>
            <span>maintenant</span>
          </p>
          <p>Les notifications de Followgrid sont prêtes.</p>
        </div>
      </div>
      <Note>C'est la seule que l'application envoie : quand vous autorisez les notifications au premier lancement.</Note>
    </div>
  );
}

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
    <div class="surface prop-messages-dialog">
      <p class="prop-messages-dialog-title">{exporting.title}</p>
      <div class="export-group">
        <span class="export-label">{exporting.destination}</span>
        <Destination />
      </div>
      <Show
        when={props.proposed}
        fallback={
          <p class="notice" role="status">
            <Icon name="triangle-alert" />
            {DENIED}
          </p>
        }
      >
        <Message
          state="error"
          title="L'export a échoué"
          text="Choisissez un autre dossier, puis réessayez."
          details={DENIED}
        />
      </Show>
      <div class="prop-messages-buttons">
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
    <div class="surface prop-messages-dialog">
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
        class="prop-messages-preview"
        data-fade={props.proposed ? "" : undefined}
        ref={(element) => (box = element)}
        tabindex="0"
        role="group"
        aria-label={exporting.preview}
      >
        <For each={SUMMARY_LINES}>{(line) => <p>{line}</p>}</For>
        <Show when={on()}>
          <p class="prop-messages-preview-head" ref={(element) => (head = element)}>
            {fr.meeting.transcription}
          </p>
          <For each={props.proposed ? NAMED : TRANSCRIPT}>{(line) => <p>{line}</p>}</For>
        </Show>
      </div>
    </div>
  );
}

export const messages: ProposalSpec = {
  id: "prop-messages",
  title: "Messages",
  why: "Chaque message montre son état d'un coup d'œil, dit ce qui s'est passé et quoi faire. Une réussite part toute seule, une alerte ou une erreur reste.",
  covers: ["F18", "N2c", "N2d", "N3a", "N3b", "N3c", "N3d", "N9f"],
  Body: () => (
    <>
      <Overview />
      <Pair
        label="Export terminé"
        before={<OldToast icon="download" title={meeting.exportedTitle("PDF")} text={`${exporting.downloads} · ${FILE}`} action={meeting.reveal} />}
        after={<Message {...EXPORTED} />}
      />
      <Pair
        label="Compte rendu copié"
        before={
          <div class="prop-messages-old-copied">
            <span>{meeting.copied}</span>
            <Button data-size="sm">
              <Icon name="share" />
              {meeting.exporter}
            </Button>
          </div>
        }
        after={<Message state="success" title="Compte rendu copié" text="Collez-le où vous voulez." />}
      />
      <Pair
        label="Modèle en téléchargement, puis prêt"
        before={
          <>
            <div class="surface prop-messages-dialog">
              <p>{was.models.downloading(42)}</p>
              <DownloadBar percent={42} label={fr.models.progressOf("Parakeet")} />
            </div>
            <div class="surface prop-messages-dialog">
              <p class="prop-messages-dialog-title">{fr.suggestion.doneTitle}</p>
              <p class="prop-hint">{fr.suggestion.doneBody}</p>
            </div>
          </>
        }
        after={
          <>
            <Message {...DOWNLOADING} />
            <Message {...READY} />
          </>
        }
      />
      <Pair
        label="Son de l'appel non entendu, pendant l'enregistrement"
        before={
          <>
            <OldToast
              type="warning"
              icon="triangle-alert"
              title={problems.captureSourceLost.title}
              text={problems.captureSourceLost.text}
            />
            <Note>Disparaît après 8 secondes. Un silence sans coupure n'est signalé nulle part.</Note>
          </>
        }
        after={
          <>
            <div class="prop-messages-live">
              <LiveCard time="12:04" warning={NOT_HEARD.call} />
            </div>
            <Note>Pas de message flottant : l'alerte reste avec l'enregistrement tant que le son ne revient pas.</Note>
          </>
        }
      />
      <Pair
        label="Compte rendu non généré, détails fermés"
        before={
          <>
            <OldToast
              type="error"
              icon="circle-alert"
              title={problems.summaryModel.title}
              text={problems.summaryModel.text}
              details={RAW}
              action={problems.openAiSettings}
            />
            <Note>Disparaît après 8 secondes.</Note>
          </>
        }
        after={<Message {...NO_SUMMARY} focused />}
      />
      <Pair
        label="Compte rendu non généré, détails ouverts"
        before={
          <OldToast
            type="error"
            icon="circle-alert"
            title={problems.summaryModel.title}
            text={problems.summaryModel.text}
            details={RAW}
            action={problems.openAiSettings}
            open
          />
        }
        after={<Message {...NO_SUMMARY} open />}
      />
      <Pair label="Export impossible" before={<ExportError />} after={<ExportError proposed />} />
      <Replay />
      <Stack />
      <div class="prop-case">
        <h4>Où ils s'affichent : en bas à droite, jamais sur le lecteur ni sur les boutons d'enregistrement</h4>
        <Place width={1280} recording label="pendant un enregistrement" />
        <Place width={900} label="au-dessus du lecteur" />
      </div>
      <SystemNotification />
      <Pair
        label="Aperçu de l'export quand on ajoute la transcription (essayez l'interrupteur dans « Après »)"
        before={<Transcript />}
        after={<Transcript proposed />}
      />
    </>
  ),
};
