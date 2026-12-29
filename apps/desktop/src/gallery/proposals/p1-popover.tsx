import { Button } from "@ui-sdk/solid/button";
import type { JSX } from "@solidjs/web";
import { For, Show } from "solid-js";
import { Icon } from "../../components/Icon";
import { PopoverView } from "../../components/PopoverView";
import { Waveform } from "../../components/Waveform";
import { t } from "../../i18n";
import type { ProposalSpec } from ".";
import { NOT_HEARD } from "./data";
import { Pair } from "./parts";
import "./p1-popover.css";

type State = "idle" | "recording" | "paused" | "silent" | "error" | "saved";

const STATES: [State, string][] = [
  ["idle", "Au repos"],
  ["recording", "En enregistrement"],
  ["paused", "En pause"],
  ["silent", "Quand le son de l'appel n'arrive pas"],
  ["error", "En cas d'erreur"],
  ["saved", "Après l'arrêt"],
];

/** Example levels: the others speak, then me. */
const HISTORY = {
  mic: Array.from({ length: 64 }, (_, i) => (i < 36 ? 0.05 : 0.3 + 0.6 * Math.abs(Math.sin(i / 2.3)))),
  system: Array.from({ length: 64 }, (_, i) => (i < 36 ? 0.3 + 0.6 * Math.abs(Math.sin(i / 1.7)) : 0.06)),
};
const SILENT = { mic: [], system: [] };
const nothing = () => undefined;

const TITLE = "Point projet — Atelier Nord";

/** Today's popover, in its fixed 380 × 460 window. */
function Before(props: { state: State }) {
  const capturing = () => ["recording", "paused", "silent"].includes(props.state);
  const status = () =>
    ({
      idle: t().popover.ready,
      recording: t().popover.recording,
      silent: t().popover.recording,
      paused: t().popover.paused,
      error: "Accès au micro refusé. Autorisez Followgrid dans les réglages.",
      saved: t().popover.meetingSaved,
    })[props.state];
  return (
    <div class="frame frame-popover">
      <PopoverView
        capturing={capturing()}
        paused={props.state === "paused"}
        title={capturing() ? TITLE : ""}
        elapsedMs={768_000}
        history={props.state === "recording" ? HISTORY : props.state === "silent" ? { mic: HISTORY.mic, system: [] } : SILENT}
        status={status()}
        warning={null}
        onToggleCapture={nothing}
        onTogglePause={nothing}
      />
    </div>
  );
}

function Shell(props: {
  label: string;
  title: string;
  line: string;
  mark?: JSX.Element;
  time?: string;
  paused?: boolean;
  rows: Row[];
  children?: JSX.Element;
}) {
  return (
    <div class="pop" data-paused={props.paused ? "" : undefined} role="group" aria-label={`Popover proposé : ${props.label}`}>
      <div class="pop-head">
        {props.mark ?? (
          <span class="brand-mark" role="img" aria-label="Followgrid">
            <Icon name="audio-lines" size={15} />
          </span>
        )}
        <strong class="pop-title">{props.title}</strong>
        <Show when={props.time}>{(time) => <time class="pop-time">{time()}</time>}</Show>
        <span class="pop-line">{props.line}</span>
      </div>
      {props.children}
      <div class="pop-rows">
        <For each={props.rows}>
          {([label, keys]) => (
            <button type="button" class="pop-row">
              {label}
              <Show when={keys}>{(shortcut) => <span class="pop-keys">{shortcut()}</span>}</Show>
            </button>
          )}
        </For>
      </div>
    </div>
  );
}

type Row = [label: string, keys?: string];
const FOOT: Row[] = [["Ouvrir Followgrid"], ["Réglages", "⌘,"]];

/** The recording dot, where the logo stands at rest. */
const Dot = () => (
  <span class="pop-mark">
    <span class="prop-live-dot" aria-hidden="true" />
  </span>
);

const Running = () => (
  <div class="pop-actions">
    <Button aria-keyshortcuts="Meta+Shift+P">Pause</Button>
    <Button data-variant="solid">Arrêter</Button>
  </div>
);

function After(props: { state: State }) {
  const views: Record<State, () => JSX.Element> = {
    idle: () => (
      <Shell label="au repos" title="Prêt à enregistrer" line="Aucun bot ne rejoint l'appel." rows={FOOT}>
        <Button class="pop-main" data-variant="solid">
          <span class="pop-dot" aria-hidden="true" />
          Enregistrer
          <span class="pop-keys">⌥⌘R</span>
        </Button>
      </Shell>
    ),
    recording: () => (
      <Shell label="en enregistrement" title="Enregistrement" line={TITLE} time="12:48" mark={<Dot />} rows={FOOT}>
        <Running />
      </Shell>
    ),
    paused: () => (
      <Shell label="en pause" title="En pause" line="Rien n'est enregistré." time="12:48" paused mark={<Dot />} rows={FOOT}>
        <div class="pop-actions">
          <Button data-variant="solid" aria-keyshortcuts="Meta+Shift+P">
            Reprendre
          </Button>
          <Button>Arrêter</Button>
        </div>
      </Shell>
    ),
    silent: () => (
      <Shell label="son de l'appel absent" title="Enregistrement" line={TITLE} time="12:48" mark={<Dot />} rows={FOOT}>
        <p class="prop-live-warning" role="status">
          <Icon name="triangle-alert" size={14} />
          {NOT_HEARD.call}
        </p>
        <Running />
      </Shell>
    ),
    error: () => (
      <Shell
        label="en cas d'erreur"
        title="Micro non autorisé"
        line="L'enregistrement n'a pas démarré."
        mark={
          <span class="pop-alert">
            <Icon name="triangle-alert" size={14} />
          </span>
        }
        rows={[["Réessayer", "⌥⌘R"], ...FOOT]}
      >
        <Button class="pop-main" data-variant="solid">
          Ouvrir les réglages du Mac
        </Button>
      </Shell>
    ),
    saved: () => (
      <Shell
        label="après l'arrêt"
        title="Réunion enregistrée"
        line={`${TITLE} · 42 min`}
        rows={[["Nouvel enregistrement", "⌥⌘R"], ...FOOT]}
      >
        <Button class="pop-main" data-variant="solid">
          Voir la réunion
        </Button>
      </Shell>
    ),
  };
  return <>{views[props.state]()}</>;
}

export const popover: ProposalSpec = {
  id: "p1-popover",
  title: "Le popover de la barre des menus",
  why: "Une petite carte de 300 px, haute comme son contenu : l'état en titre, un bouton principal, puis des lignes de menu. Plus d'orbe, de dégradé ni de niveaux pendant l'enregistrement : seul un son qui n'arrive pas est signalé, avec quoi faire.",
  covers: ["O1", "F7", "F8", "F9 (Enregistrer)"],
  Body: () => (
    <For each={STATES}>
      {([state, label]) => (
        <div class="prop-popover">
          <Pair label={label} before={<Before state={state} />} after={<After state={state} />} />
        </div>
      )}
    </For>
  ),
};
