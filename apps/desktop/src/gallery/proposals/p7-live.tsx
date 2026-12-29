import { Button } from "@ui-sdk/solid/button";
import type { AiSettingsDto, MeetingDto, PreparationDto } from "@followgrid/protocol-ts";
import type { JSX } from "@solidjs/web";
import { For, Show } from "solid-js";
import { Icon } from "../../components/Icon";
import type { MeetingGroup } from "../../components/Sidebar";
import { ActionCards } from "../../main/ActionCards";
import { PlayerBar } from "../../main/PlayerBar";
import { PreparationCard } from "../../main/Preparation";
import { Summary } from "../../main/Summary";
import type { ProposalSpec } from ".";
import { GROUPS, NOTES, SEGMENTS } from "./data";
import { LiveCard, MeetingPage, Notes, OldNotes, Pair, VoiceLine, Win } from "./parts";
import "./p7-live.css";

const nothing = () => undefined;
const TITLE = "Point produit — feuille de route T1";

type Stage = "recording" | "paused" | "transcribing" | "summarizing";
const live = (stage: Stage) => stage === "recording" || stage === "paused";

const preparation = (stage: Stage): PreparationDto | null =>
  stage === "transcribing"
    ? { stage, done_ms: 454_000, total_ms: 1_080_000, eta_ms: 60_000 }
    : stage === "summarizing"
      ? { stage, done_ms: 1_080_000, total_ms: 1_080_000, eta_ms: null }
      : null;

const meetingAt = (stage: Stage) =>
  ({
    status: live(stage) ? "recording" : "preparing",
    transcript_state: stage === "summarizing" ? "done" : "pending",
    summary_state: "pending",
    preparation: preparation(stage),
  }) as MeetingDto;

const SETTINGS = {
  summary_engine: "cloud",
  summary_language: "auto",
  base_url: "https://generativelanguage.googleapis.com/v1beta/openai",
} as AiSettingsDto;

/** The sidebar list with today's call on top. */
const groups = (stage: Stage): MeetingGroup[] => [
  {
    label: "Aujourd'hui",
    rows: [
      {
        id: "live",
        label: TITLE,
        time: "14:00",
        recording: live(stage),
        detail: {
          recording: "en cours",
          paused: "en cours",
          transcribing: "Transcription (1/3) · 42 %",
          summarizing: "Compte rendu (2/3)…",
        }[stage],
        preparing: stage === "transcribing" ? [0.42, 0, 0] : stage === "summarizing" ? [1, 0.5, 0] : undefined,
      },
    ],
  },
  ...GROUPS.slice(1),
];

const meta = (stage: Stage) => `Samedi 5 décembre · 14:00 · ${live(stage) ? "en cours" : "18 min"}`;

const Player = () => (
  <PlayerBar
    os="macos"
    playable
    playing={false}
    playedMs={0}
    durationMs={1_080_000}
    rate={1}
    onToggle={nothing}
    onBack={nothing}
    onRate={nothing}
    onSeek={nothing}
  />
);

function Before(props: { width: number; stage: Stage }) {
  return (
    <Win
      width={props.width}
      height={live(props.stage) ? 720 : 820}
      label="Réunion en cours, version actuelle"
      groups={groups(props.stage)}
      selected="live"
      liveMeeting={live(props.stage) ? "live" : null}
      livePaused={props.stage === "paused"}
    >
      <MeetingPage waiting={0}>
        <header class="meeting-head">
          <div class="meeting-title">
            <p class="meeting-meta">{meta(props.stage)}</p>
            <div class="title-row">
              <h1>{TITLE}</h1>
              <button type="button" class="icon-button" aria-label="Renommer la réunion">
                <Icon name="pencil" />
              </button>
            </div>
            <p class="meeting-legend">
              <span data-source="mic">Vous</span>
              <span data-source="system">Les autres</span>
              <span class="badge">
                <Icon name="lock" size={12} />
                Capturé localement
              </span>
            </p>
          </div>
        </header>
        <div class="notes-layout">
          <div class="column">
            <Summary
              summary={null}
              meeting={meetingAt(props.stage)}
              settings={SETTINGS}
              onSeek={nothing}
              onOpenSettings={nothing}
              onSummarize={nothing}
            />
            <OldNotes notes={NOTES} />
          </div>
          <ActionCards cards={[]} onCard={nothing} />
        </div>
      </MeetingPage>
      <Player />
    </Win>
  );
}

const LEVELS: [number, number] = [0.25, 0.7];

function After(props: { width: number; stage: Stage }) {
  return (
    <Win
      width={props.width}
      height={live(props.stage) ? 720 : 820}
      proposed
      class="prop-editorial"
      label="Réunion en cours, version proposée"
      groups={groups(props.stage)}
      selected="live"
      card={
        live(props.stage) ? <LiveCard paused={props.stage === "paused"} time="12:48" levels={LEVELS} /> : undefined
      }
    >
      <MeetingPage bare={live(props.stage)} waiting={0}>
        <header class="prop-head">
          <p class="meeting-meta">{meta(props.stage)}</p>
          <div class="title-row">
            <h1>{TITLE}</h1>
            <button type="button" class="icon-button" aria-label="Renommer la réunion">
              <Icon name="pencil" />
            </button>
          </div>
          <p class="meeting-legend">
            <span data-source="mic">Vous</span>
            <span data-source="system">Les autres</span>
            <span class="prop-local">
              <Icon name="lock" size={12} />
              Capturé localement
            </span>
          </p>
          <Show
            when={props.stage === "summarizing"}
            fallback={
              <>
                <VoiceLine />
                <p class="prop-hint">Qui a parlé quand : la ligne se dessine après la transcription.</p>
              </>
            }
          >
            <VoiceLine segments={SEGMENTS} totalMs={2_520_000} />
          </Show>
        </header>
        <Show when={!live(props.stage)}>
          <div class="prop-progress" data-stage={props.stage}>
            <PreparationCard preparation={preparation(props.stage)!} settings={SETTINGS} />
            <Show when={props.stage === "summarizing"}>
              <p class="prop-hint">Vos notes restent modifiables. Elles ne seront jamais écrasées.</p>
            </Show>
          </div>
        </Show>
        <Notes notes={NOTES} />
        <Show when={live(props.stage)}>
          <p class="prop-hint">Le compte rendu apparaîtra après l'appel.</p>
        </Show>
      </MeetingPage>
      <Show when={!live(props.stage)}>
        <Player />
      </Show>
    </Win>
  );
}

/** Today's sidebar card, with the markup of components/Sidebar.tsx. */
const OldCard = (props: { paused?: boolean }) => (
  <div class="live-card">
    <Button class="meeting live" data-variant="ghost">
      <span class="rec" data-paused={props.paused ? "" : undefined}>
        {props.paused ? "En pause" : "REC"}
      </span>
      Enregistrement en cours
    </Button>
    <div class="live-controls">
      <Button data-variant="ghost">{props.paused ? "Reprendre" : "Pause"}</Button>
      <Button data-variant="solid">Arrêter</Button>
    </div>
  </div>
);

/** One sidebar card with what it shows written under it. */
const Card = (props: { label: string; children: JSX.Element }) => (
  <figure>
    {props.children}
    <figcaption>{props.label}</figcaption>
  </figure>
);

const CASES: { label: string; width: number; stage: Stage }[] = [
  { label: "En enregistrement, fenêtre de 1280 px (chrono et niveaux d'exemple)", width: 1280, stage: "recording" },
  { label: "En pause, fenêtre de 900 px", width: 900, stage: "paused" },
  { label: "Après l'arrêt : transcription, 1280 px", width: 1280, stage: "transcribing" },
  { label: "Puis compte rendu, 900 px : la même progression", width: 900, stage: "summarizing" },
];

export const liveMeeting: ProposalSpec = {
  id: "p7-en-cours",
  title: "Pendant la réunion",
  why: "L'enregistrement se voit d'un coup d'œil : une carte avec le chrono et un niveau par voix prend la place du bouton de démarrage. Vos notes passent devant, sans carte vide, sans export ni lecteur tant que l'appel dure.",
  covers: ["F2", "S1", "N3a (silence)", "N8a", "N8b", "N8c", "N8d", "N8e", "N8f"],
  Body: () => (
    <>
      <p class="prop-hint">
        Le chrono et les niveaux sont des exemples figés. L'alerte de silence n'existe pas encore : elle reste à
        développer.
      </p>
      <Pair label={CASES[0]!.label} stack before={<Before {...CASES[0]!} />} after={<After {...CASES[0]!} />} />
      <Pair
        label="La carte : en enregistrement, en pause, et quand les autres ne s'entendent pas"
        stack
        before={
          <div class="prop-cards">
            <Card label="En enregistrement">
              <OldCard />
            </Card>
            <Card label="En pause">
              <OldCard paused />
            </Card>
            <Card label="Silence : rien ne le signale">
              <OldCard />
            </Card>
          </div>
        }
        after={
          <div class="prop-cards">
            <Card label="En enregistrement (niveaux d'exemple)">
              <LiveCard time="12:48" levels={LEVELS} />
            </Card>
            <Card label="En pause">
              <LiveCard paused time="12:48" levels={LEVELS} />
            </Card>
            <Card label="Silence d'un côté">
              <LiveCard
                time="12:48"
                levels={[0.25, 0]}
                warning="Aucun son des autres depuis 1 min. Vérifiez que l'appel s'entend sur cet ordinateur."
              />
            </Card>
          </div>
        }
      />
      <For each={CASES.slice(1)}>
        {(shown) => (
          <Pair label={shown.label} stack before={<Before {...shown} />} after={<After {...shown} />} />
        )}
      </For>
    </>
  ),
};
