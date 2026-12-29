import { Button } from "@ui-sdk/solid/button";
import { Tabs, TabsList, TabsTab } from "@ui-sdk/solid/tabs";
import type { JSX } from "@solidjs/web";
import type { NoteDto, SegmentDto } from "@followgrid/protocol-ts";
import { createSignal, For, onSettled, Show } from "solid-js";
import { Icon } from "../../components/Icon";
import { Sidebar, SidebarToggles, type MeetingGroup } from "../../components/Sidebar";
import { Moments } from "../../main/Moments";
import { laneBars, talkShare } from "../../main/transcriptView";
import { GROUPS } from "./data";

/**
 * "Avant" beside "Après", stacked when the page is narrow or with `stack`. "Avant" is a picture of
 * the old state, so it is inert.
 */
export function Pair(props: { label?: string; stack?: boolean; before: JSX.Element; after: JSX.Element }) {
  return (
    <div class="prop-case">
      <Show when={props.label}>{(label) => <h4>{label()}</h4>}</Show>
      <div class="prop-pair" data-stack={props.stack ? "" : undefined}>
        <div class="prop-side">
          <span class="prop-tag">Avant</span>
          <div inert>{props.before}</div>
        </div>
        <div class="prop-side">
          <span class="prop-tag" data-after="">
            Après
          </span>
          <div class="prop-after">{props.after}</div>
        </div>
      </div>
    </div>
  );
}

/** The logo and name, with the markup of components/Sidebar.tsx. */
export const Brand = () => (
  <p class="brand">
    <span class="brand-mark" aria-hidden="true">
      <Icon name="audio-lines" size={15} />
    </span>
    Followgrid
  </p>
);

/** Draws a fixed-width window, scaled down when the page is narrower. */
export function Fit(props: { width: number; children: JSX.Element }) {
  let box!: HTMLDivElement;
  const [zoom, setZoom] = createSignal(1);
  onSettled(() => {
    const observer = new ResizeObserver(([entry]) => setZoom(Math.min(1, entry!.contentRect.width / props.width)));
    observer.observe(box);
    return () => observer.disconnect();
  });
  return (
    <div ref={(element) => (box = element)}>
      <div style={{ width: `${props.width}px`, zoom: zoom() }}>{props.children}</div>
    </div>
  );
}

const nothing = () => undefined;

interface WinProps {
  width: number;
  height?: number;
  /** The proposed window: logo beside the traffic lights, start button renamed. */
  proposed?: boolean;
  collapsed?: boolean;
  label: string;
  class?: string;
  groups?: MeetingGroup[];
  selected?: string | null;
  /** Today's live card, drawn by the app's sidebar. */
  liveMeeting?: string | null;
  livePaused?: boolean;
  waiting?: number;
  /** The proposed live card, which takes the start button's place. */
  card?: JSX.Element;
  /** The content of `main.detail`. */
  children: JSX.Element;
}

/** The main window in a frame, with the app's own sidebar. */
export function Win(props: WinProps) {
  let frame!: HTMLDivElement;
  let spare: HTMLDivElement | undefined;
  // Without data-os the sidebar writes "Ctrl+" for ⌘. The proposal also renames the start button, whose
  // label comes from the app's strings, and puts its live card where that button was.
  onSettled(() => {
    const shortcut = frame.querySelector(".sidebar-foot .kbd");
    if (shortcut) shortcut.textContent = "⌘,";
    const label = props.proposed ? frame.querySelector(".new-recording")?.lastChild : null;
    if (label) label.textContent = "Enregistrer";
    const card = spare?.firstElementChild;
    if (card) frame.querySelector(".sidebar .brand")!.after(card);
  });
  return (
    <Fit width={props.width}>
      <div
        class={`prop-win ${props.class ?? ""}`}
        style={props.height ? { height: `${props.height}px` } : undefined}
        ref={(element) => (frame = element)}
        data-narrow={props.width < 1024 ? "" : undefined}
        data-card={props.card ? "" : undefined}
        role="group"
        aria-label={`${props.label}, ${props.width} px`}
      >
        <div class="layout" data-collapsed={props.collapsed ? "" : undefined}>
          <Sidebar
            query=""
            onQuery={nothing}
            searchOpen={false}
            onToggleSearch={nothing}
            liveMeeting={props.liveMeeting ?? null}
            livePaused={props.livePaused ?? false}
            onTogglePause={nothing}
            onStop={nothing}
            groups={props.groups ?? GROUPS}
            selected={props.selected === undefined ? "m3" : props.selected}
            onSelect={nothing}
            onNewRecording={nothing}
            waiting={props.waiting ?? 2}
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
          <main class="detail">{props.children}</main>
        </div>
        <span class="prop-lights" role="img" aria-label="Boutons de fenêtre macOS, simulés">
          <i />
          <i />
          <i />
        </span>
        <Show when={props.card}>
          <div hidden ref={(element) => (spare = element)}>
            {props.card}
          </div>
        </Show>
      </div>
    </Fit>
  );
}

/** The meeting toolbar and, under it, a page. `bare` drops Export and the menu, as while recording. */
export function MeetingPage(props: { tab?: "notes" | "transcription"; bare?: boolean; waiting?: number; children: JSX.Element }) {
  return (
    <Tabs class="meeting-detail" value={props.tab ?? "notes"}>
      <div class="toolbar">
        <TabsList aria-label="Sections de la réunion">
          <TabsTab value="notes">Notes</TabsTab>
          <TabsTab value="transcription">Transcription</TabsTab>
          <TabsTab value="actions">{(props.waiting ?? 2) > 0 ? `Actions · ${props.waiting ?? 2}` : "Actions"}</TabsTab>
        </TabsList>
        <Show when={!props.bare}>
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
        </Show>
      </div>
      {props.children}
    </Tabs>
  );
}

/** Who spoke when, mine above the line and the others' below. Without lines, a resting line: never made up. */
export function VoiceLine(props: { segments?: SegmentDto[]; totalMs?: number }) {
  const lines = () => props.segments ?? [];
  const share = () => talkShare(lines());
  return (
    <div
      class="prop-voice"
      role="img"
      data-rest={lines().length === 0 ? "" : undefined}
      aria-label={
        lines().length === 0
          ? "Ligne des deux voix, au repos"
          : `Qui a parlé quand : vous ${share().mic} %, les autres ${share().system} %`
      }
    >
      <For each={["mic", "system"] as const}>
        {(source) => (
          <span data-source={source}>
            <For each={laneBars(lines(), source, props.totalMs ?? 0)}>
              {(bar) => <i style={{ left: `${bar.left * 100}%`, width: `${bar.width * 100}%` }} />}
            </For>
          </span>
        )}
      </For>
    </div>
  );
}

/** One level of the live card; the fill moves with transform only. */
const Level = (props: { label: string; source: "mic" | "system"; value: number }) => (
  <div class="prop-meter" data-source={props.source}>
    <span>{props.label}</span>
    <i role="meter" aria-label={`Niveau, ${props.label}`} aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(props.value * 100)}>
      <b style={{ transform: `scaleX(${props.value})` }} />
    </i>
  </div>
);

/** The proposed sidebar card while recording: state, timer, one level per voice, the two controls. */
export function LiveCard(props: {
  paused?: boolean;
  time: string;
  levels: [mic: number, others: number];
  warning?: string;
  ref?: (element: HTMLDivElement) => void;
}) {
  return (
    <div class="live-card" ref={(element) => props.ref?.(element)} data-paused={props.paused ? "" : undefined}>
      <p class="prop-live-head">
        <span class="prop-live-dot" aria-hidden="true" />
        <strong>{props.paused ? "En pause" : "Enregistrement"}</strong>
        <time>{props.time}</time>
      </p>
      <Show when={!props.paused} fallback={<p class="prop-live-still">Rien n'est enregistré.</p>}>
        <Level label="Vous" source="mic" value={props.levels[0]} />
        <Level label="Les autres" source="system" value={props.levels[1]} />
      </Show>
      <Show when={props.warning}>
        {(message) => (
          <p class="prop-live-warning" role="status">
            <Icon name="triangle-alert" size={14} />
            {message()}
          </p>
        )}
      </Show>
      <div class="live-controls">
        <Show
          when={props.paused}
          fallback={
            <>
              <Button>Pause</Button>
              <Button data-variant="solid">Arrêter</Button>
            </>
          }
        >
          <Button data-variant="solid">Reprendre</Button>
          <Button>Arrêter</Button>
        </Show>
      </div>
    </div>
  );
}

const MARKS = ["Décision", "Action", "Question"];

/** The note editor's look, without the editor: the gallery saves nothing. */
const Editor = () => (
  <div class="editor">
    <div class="ProseMirror" role="textbox" aria-multiline="true" aria-label="Vos notes" tabindex="0">
      <p>Écrivez ici…</p>
    </div>
  </div>
);

/** "Vos notes" as proposed: the markers grouped under one label, then the lines and the editor. */
export function Notes(props: { notes: NoteDto[] }) {
  return (
    <section class="prop-notes" aria-label="Vos notes">
      <div class="prop-section-head">
        <h2>Vos notes</h2>
        <span class="prop-hint">Jamais réécrites par l'IA.</span>
      </div>
      <div class="prop-marks" role="group" aria-label="Marquer ce moment">
        <span aria-hidden="true">Marquer ce moment</span>
        <For each={MARKS}>{(mark) => <Button data-size="sm">{mark}</Button>}</For>
      </div>
      <Moments notes={props.notes} onSeek={nothing} />
      <Editor />
    </section>
  );
}

/** "Vos notes" as it is today. */
export function OldNotes(props: { notes: NoteDto[] }) {
  return (
    <section class="your-notes">
      <div class="notes-head">
        <Icon name="pencil" />
        <h2>Vos notes</h2>
        <span class="hint">jamais réécrites par l'IA</span>
        <span class="notes-marks">
          <For each={MARKS}>
            {(mark) => (
              <Button data-variant="ghost" data-size="sm">
                + {mark}
              </Button>
            )}
          </For>
        </span>
      </div>
      <div class="notes-body">
        <Moments notes={props.notes} onSeek={nothing} />
        <Editor />
      </div>
    </section>
  );
}
