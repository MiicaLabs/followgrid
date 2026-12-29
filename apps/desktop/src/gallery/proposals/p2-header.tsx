import { Button } from "@ui-sdk/solid/button";
import { Tabs, TabsList, TabsTab } from "@ui-sdk/solid/tabs";
import { For, Show, onSettled } from "solid-js";
import { Icon } from "../../components/Icon";
import { Sidebar, SidebarToggles } from "../../components/Sidebar";
import { Summary } from "../../main/Summary";
import type { ProposalSpec } from ".";
import { GROUPS, MEETING, READY, SUMMARY } from "./data";
import { Brand, Fit, Pair } from "./parts";
import "./p2-header.css";

const nothing = () => undefined;

const CASES = [
  { label: "Fenêtre de 1280 px, barre latérale ouverte", width: 1280, collapsed: false },
  { label: "Fenêtre de 1280 px, barre latérale masquée", width: 1280, collapsed: true },
  { label: "Fenêtre de 900 px, barre latérale ouverte", width: 900, collapsed: false },
  { label: "Fenêtre de 900 px, barre latérale masquée", width: 900, collapsed: true },
];

/** The top of the main window. */
function TopOfWindow(props: { width: number; collapsed: boolean; proposed?: boolean }) {
  let frame!: HTMLDivElement;
  // Without data-os the sidebar writes "Ctrl+" for ⌘. The proposal also renames the start button, whose
  // label comes from the app's strings.
  onSettled(() => {
    const shortcut = frame.querySelector(".sidebar-foot .kbd");
    if (shortcut) shortcut.textContent = "⌘,";
    const label = props.proposed ? frame.querySelector(".new-recording")?.lastChild : null;
    if (label) label.textContent = "Enregistrer";
  });
  return (
    <Fit width={props.width}>
      <div
        class="prop-win"
        ref={(element) => (frame = element)}
        data-narrow={props.width < 1024 ? "" : undefined}
        role="group"
        aria-label={`Haut de la fenêtre principale, ${props.width} px`}
      >
        <div class="layout" data-collapsed={props.collapsed ? "" : undefined}>
          <Sidebar
            query=""
            onQuery={nothing}
            searchOpen={false}
            onToggleSearch={nothing}
            liveMeeting={null}
            livePaused={false}
            onTogglePause={nothing}
            onStop={nothing}
            groups={GROUPS}
            selected="m3"
            onSelect={nothing}
            onNewRecording={nothing}
            waiting={2}
            onOpenWaiting={nothing}
            onCollapse={nothing}
            settingsOpen={false}
            onOpenSettings={nothing}
          />
          <Show when={props.collapsed}>
            <Show
              when={props.proposed}
              fallback={<SidebarToggles class="sidebar-reveal" collapsed onSearch={nothing} onToggle={nothing} />}
            >
              <div class="prop-titlebar">
                <Brand />
                <SidebarToggles class="sidebar-top" collapsed onSearch={nothing} onToggle={nothing} />
              </div>
            </Show>
          </Show>
          <main class="detail">
            <Tabs class="meeting-detail" defaultValue="notes">
              <div class="toolbar">
                <TabsList aria-label="Sections de la réunion">
                  <TabsTab value="notes">Notes</TabsTab>
                  <TabsTab value="transcription">Transcription</TabsTab>
                  <TabsTab value="actions">Actions · 2</TabsTab>
                </TabsList>
                <span class="toolbar-actions">
                  <span class="toolbar-group">
                    <Button data-size="sm">
                      <Icon name="share" />
                      Exporter
                    </Button>
                    <button type="button" class="icon-button" aria-label="Autres actions">
                      <Icon name="ellipsis" />
                    </button>
                  </span>
                </span>
              </div>
              <header class="meeting-head">
                <div class="meeting-title">
                  <p class="meeting-meta">{MEETING.meta}</p>
                  <div class="title-row">
                    <h1>{MEETING.title}</h1>
                  </div>
                  <p class="meeting-legend">
                    <span data-source="mic">Vous</span>
                    <span data-source="system">Les autres</span>
                  </p>
                </div>
              </header>
              <Summary summary={SUMMARY} meeting={READY} settings={null} onSeek={nothing} onOpenSettings={nothing} onSummarize={nothing} />
            </Tabs>
          </main>
        </div>
        <span class="prop-lights" role="img" aria-label="Boutons de fenêtre macOS, simulés">
          <i />
          <i />
          <i />
        </span>
      </div>
    </Fit>
  );
}

export const header: ProposalSpec = {
  id: "p2-entete",
  title: "En-tête et onglets",
  why: "Le logo et le nom montent à côté des boutons de fenêtre : boutons, logo, recherche et barre latérale tiennent sur une seule ligne. Les onglets prennent la piste grise des Réglages.",
  covers: ["O2", "O3", "O6", "F17 (compteur)"],
  Body: () => (
    <>
      <p class="prop-hint">
        Les trois pastilles en haut à gauche simulent les boutons de fenêtre du Mac. À 900 px, la barre latérale passe de
        232 à 264 px pour que la ligne tienne.
      </p>
      <For each={CASES}>
        {(size) => (
          <Pair
            label={size.label}
            stack
            before={<TopOfWindow width={size.width} collapsed={size.collapsed} />}
            after={<TopOfWindow width={size.width} collapsed={size.collapsed} proposed />}
          />
        )}
      </For>
    </>
  ),
};
