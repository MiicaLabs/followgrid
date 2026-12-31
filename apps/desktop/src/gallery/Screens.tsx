import { For, createSignal } from "solid-js";
import type { MeetingDto } from "@followgrid/protocol-ts";
import { Button, ICON_BUTTON } from "../components/Button";
import { Tabs, TabsList, TabsTab } from "../components/Tabs";
import { ActionBanner } from "../actions/ActionCards";
import { Icon } from "../components/Icon";
import { Moments } from "../meeting/Moments";
import { SpeechLanes } from "../meeting/SpeechLanes";
import { Summary } from "../meeting/Summary";
import { PopoverView } from "../popover/PopoverView";
import { AiSettings } from "../settings/AiSettings";
import { AudioPermissions } from "../settings/AudioPermissions";
import { Sidebar } from "../sidebar/Sidebar";
import { card, SAMPLE_SUMMARY, SAMPLE_NOTES, SAMPLE_SEGMENTS, SAMPLE_GROUPS } from "./samples";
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

/** The main window at the size of the design board and in a narrower one, where a call is being recorded. */
const MAIN_FRAMES = [
  { width: 1280, height: 820, live: false },
  { width: 1100, height: 720, live: true },
];

/** The settings, the menu bar panel and the main window with sample data. */
export function Screens() {
  const [query, setQuery] = createSignal("");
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
          <div class="layout">
            <Sidebar
              query={query()}
              onQuery={setQuery}
              liveMeeting={size.live ? "m4" : null}
              livePaused={false}
              liveElapsedMs={768_000}
              liveWarning={null}
              onTogglePause={() => undefined}
              onStop={() => undefined}
              groups={SAMPLE_GROUPS}
              selected={selected()}
              onSelect={setSelected}
              onNewRecording={() => undefined}
              searchOpen={size.live}
              onToggleSearch={() => undefined}
              waiting={2}
              onOpenWaiting={() => undefined}
              onCollapse={() => undefined}
              settingsOpen={false}
              onOpenSettings={() => undefined}
            />
            <main class="detail">
              <Tabs class="meeting-detail" value="notes">
                <div class="toolbar">
                  <TabsList aria-label="Meeting sections">
                    <TabsTab value="notes">Notes</TabsTab>
                    <TabsTab value="transcription">Transcription</TabsTab>
                    <TabsTab value="actions">Actions · 2</TabsTab>
                  </TabsList>
                  <span class="toolbar-actions">
                    <Button>
                      <Icon name="share" />
                      Export
                    </Button>
                    <button type="button" class={ICON_BUTTON} aria-label="More actions">
                      <Icon name="ellipsis" />
                    </button>
                  </span>
                </div>
                <header class="meeting-head">
                  <div class="meeting-kicker">
                    <p class="meeting-meta">Saturday 5 December · 09:30 · 42 min · Zoom</p>
                    <span class="meeting-source">
                      <span>
                        <Icon name="lock" size={14} />
                        Captured locally
                      </span>
                    </span>
                  </div>
                  <div class="title-row">
                    <h1>Point produit — roadmap T1</h1>
                    <button type="button" class={ICON_BUTTON} aria-label="Rename the meeting">
                      <Icon name="pencil" />
                    </button>
                  </div>
                  <SpeechLanes segments={SAMPLE_SEGMENTS} durationMs={1_080_000} onSeek={() => undefined} />
                </header>
                <div class="column">
                  <ActionBanner cards={[card("pending_review")]} onOpen={() => undefined} />
                  <Summary
                    summary={SAMPLE_SUMMARY}
                    meeting={{ status: "ready" } as MeetingDto}
                    settings={null}
                    onSeek={() => undefined}
                    onOpenSettings={() => undefined}
                    onSummarize={() => undefined}
                  />
                  <section class="your-notes" aria-label="Vos notes">
                    <div class="notes-head">
                      <h2>Vos notes</h2>
                      <span class="text-meta text-text-secondary">Jamais réécrites par l'IA.</span>
                    </div>
                    <div class="notes-marks">
                      <span>Marquer ce moment</span>
                      <Button size="sm">Décision</Button>
                      <Button size="sm">Action</Button>
                      <Button size="sm">Question</Button>
                    </div>
                    <Moments notes={SAMPLE_NOTES} onSeek={() => undefined} />
                    <div class="editor" style={{ "--placeholder": '"Écrivez… Tapez / pour marquer une Décision, une Action ou une Question."' }}>
                      <div class="ProseMirror">
                        <p>
                          <br />
                        </p>
                      </div>
                    </div>
                  </section>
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
