import { For, createSignal } from "solid-js";
import type { MeetingDto } from "@followgrid/protocol-ts";
import { LAYOUT, PANE } from "../components/pane";
import { Tabs } from "../components/Tabs";
import { ActionBanner } from "../actions/ActionCards";
import { MeetingHead } from "../meeting/MeetingHead";
import { MeetingToolbar } from "../meeting/MeetingToolbar";
import { Summary } from "../meeting/Summary";
import { PopoverView } from "../popover/PopoverView";
import { AiSettings } from "../settings/AiSettings";
import { AudioPermissions } from "../settings/AudioPermissions";
import { Sidebar } from "../sidebar/Sidebar";
import { card, SAMPLE_SUMMARY, SAMPLE_SEGMENTS, SAMPLE_GROUPS } from "./samples";
import { Section, Specimen } from "./Section";

const POPOVER_IDLE = { capture: null, elapsedMs: 0, saved: null, failure: null, warning: null };

const POPOVER_STATES = [
  POPOVER_IDLE,
  { ...POPOVER_IDLE, capture: { title: "Discovery call, Acme", paused: false }, elapsedMs: 768_000 },
  {
    ...POPOVER_IDLE,
    capture: { title: "Weekly sync", paused: true },
    elapsedMs: 1_325_000,
    warning: { code: "capture_source_lost", message: "" },
  },
  { ...POPOVER_IDLE, saved: { meetingId: "m1", title: "Weekly sync", durationMs: 2_520_000 } },
  { ...POPOVER_IDLE, failure: { kind: "start" as const, message: "Microphone access was denied." } },
];

const SAMPLE_MEETING = {
  title: "Point produit — roadmap T1",
  status: "ready",
  transcript_state: "done",
  started_at_ms: new Date(2026, 11, 5, 9, 30).getTime(),
  ended_at_ms: new Date(2026, 11, 5, 10, 12).getTime(),
  transcript_engine: "local",
} as MeetingDto;

/** The main window at the size of the design board and in a narrower one, where a call is being recorded. */
const MAIN_FRAMES = [
  { width: 1280, height: 820, live: false },
  { width: 1100, height: 720, live: true },
];

/** The settings, the menu bar panel and the main window with sample data. */
export function Screens() {
  const [selected, setSelected] = createSignal<string | null>("m3");

  return (
    <>
      <Section id="reglages" title="Réglages" note="Boards 3.6 et 3.7 : les vraies vues des réglages IA et Autorisations, branchée sur de fausses réponses du daemon (la galerie n'a pas de shell).">
        <Specimen label="Réglages · IA (3.6)">
          <div class="@container/detail w-160 max-w-full">
            <AiSettings />
          </div>
        </Specimen>
        <Specimen label="Réglages · Autorisations (3.7)">
          <div class="@container/detail w-160 max-w-full">
            <AudioPermissions meetingLive={false} />
          </div>
        </Specimen>
      </Section>

      <Section id="ecrans" title="Écrans" note="Les vraies vues de l'app avec des données d'exemple : le popover de la barre de menus (300 px de large, haut comme son contenu) et la fenêtre principale.">
        <div class="flex flex-wrap items-start gap-6">
          <For each={POPOVER_STATES}>
            {(state) => (
              <div class="w-75 overflow-hidden rounded-card-lg bg-surface-canvas shadow-segment">
                <PopoverView
                  {...state}
                  onStart={() => undefined}
                  onStop={() => undefined}
                  onTogglePause={() => undefined}
                  onRetry={() => undefined}
                  onOpen={() => undefined}
                />
              </div>
            )}
          </For>
        </div>
        <div class="flex flex-col items-start gap-6 overflow-x-auto">
        <For each={MAIN_FRAMES}>
          {(size) => (
        <div class="flex-none overflow-hidden rounded-card-lg bg-surface-canvas shadow-segment [&_.layout]:h-full!" style={{ width: `${size.width}px`, height: `${size.height}px` }}>
          <div class={LAYOUT}>
            <Sidebar
              onSearch={() => undefined}
              liveMeeting={size.live ? "m4" : null}
              livePaused={false}
              liveElapsedMs={768_000}
              liveWarning={null}
              onTogglePause={() => undefined}
              onStop={() => undefined}
              groups={SAMPLE_GROUPS}
              selected={selected()}
              page={null}
              onOpenHome={() => undefined}
              onSeen={() => undefined}
              onSelect={setSelected}
              onNewRecording={() => undefined}
              waiting={2}
              onOpenWaiting={() => undefined}
              onCollapse={() => undefined}
              onOpenSettings={() => undefined}
            />
            <main class={PANE}>
              <Tabs class="meeting-detail flex flex-col gap-4" value="notes">
                <MeetingToolbar
                  scrolled={false}
                  waitingCards={2}
                  actions={{ onExport: () => undefined, onMenu: () => undefined }}
                />
                <div class="mx-auto flex w-full max-w-190 flex-col gap-9">
                  <MeetingHead
                    ref={() => undefined}
                    paused={false}
                    meetingId="m3"
                    title="Point produit — roadmap T1"
                    meeting={SAMPLE_MEETING}
                    segments={SAMPLE_SEGMENTS}
                    durationMs={1_080_000}
                    renaming={false}
                    onRenaming={() => undefined}
                    playing={false}
                    onPlay={() => undefined}
                    onSeek={() => undefined}
                    onFailure={() => undefined}
                  />
                  <ActionBanner cards={[card("pending_review")]} onOpen={() => undefined} />
                  <Summary
                    summary={SAMPLE_SUMMARY}
                    meeting={SAMPLE_MEETING}
                    settings={null}
                    onSeek={() => undefined}
                    onOpenSettings={() => undefined}
                    onMenu={() => undefined}
                    onSummarize={() => undefined}
                    onDelete={() => undefined}
                  />
                </div>
              </Tabs>
            </main>
          </div>
        </div>
          )}
        </For>
        </div>
      </Section>
    </>
  );
}
