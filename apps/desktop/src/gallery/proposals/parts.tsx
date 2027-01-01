import { Button } from "@ui-sdk/solid/button";
import { Tabs, TabsList, TabsTab } from "@ui-sdk/solid/tabs";
import type { JSX } from "@solidjs/web";
import type { NoteDto } from "@followgrid/protocol-ts";
import { createSignal, For, onSettled, Show } from "solid-js";
import { Icon } from "../Icon";
import { Sidebar, SidebarToggles, type MeetingGroup } from "../../components/Sidebar";
import { Moments } from "../../main/Moments";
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
  waiting?: number;
  /** The queue is the page shown. */
  queueOpen?: boolean;
  /** A live card: the proposed one takes the start button's place, the old one stood under the entries. */
  card?: JSX.Element;
  /** The content of `main.detail`. */
  children: JSX.Element;
}

/** The main window in a frame, with the app's own sidebar. */
export function Win(props: WinProps) {
  let frame!: HTMLDivElement;
  let spare: HTMLDivElement | undefined;
  let idle: HTMLDivElement | undefined;
  // Without data-os the sidebar writes "Ctrl+" for ⌘. The proposal also renames the start button, whose
  // label comes from the app's strings, and puts its live card where that button was.
  onSettled(() => {
    const shortcut = frame.querySelector(".sidebar-foot .kbd");
    if (shortcut) shortcut.textContent = "⌘,";
    const label = props.proposed ? frame.querySelector(".new-recording")?.lastChild : null;
    if (label) label.textContent = "Enregistrer";
    // With nothing waiting, the old window kept the queue's entry, greyed.
    const entry = idle?.firstElementChild;
    if (entry) frame.querySelector(".sidebar .meetings-scroll")!.before(entry);
    const card = spare?.firstElementChild;
    if (!card) return;
    if (props.proposed) return frame.querySelector(".sidebar .sidebar-top")!.after(card);
    // The old card stood under the entries, with the start button greyed.
    frame.querySelector(".new-recording")?.setAttribute("disabled", "");
    frame.querySelector(".new-recording")?.setAttribute("data-disabled", "");
    frame.querySelector(".sidebar .nav-entries")!.after(card);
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
            liveMeeting={null}
            livePaused={false}
            liveElapsedMs={0}
            liveWarning={null}
            onTogglePause={nothing}
            onStop={nothing}
            groups={props.groups ?? GROUPS}
            selected={props.selected === undefined ? "m3" : props.selected}
            onSelect={nothing}
            onNewRecording={nothing}
            waiting={props.waiting ?? 2}
            queueOpen={props.queueOpen}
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
        <Show when={!props.proposed && props.waiting === 0}>
          <div hidden ref={(element) => (idle = element)}>
            <div class="nav-entries">
              <Button class="nav-entry" data-variant="ghost" disabled>
                <span class="nav-label">Actions à valider</span>
              </Button>
            </div>
          </div>
        </Show>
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

/** The proposed sidebar card while recording: state, timer, the two controls, and a sound not heard. */
export function LiveCard(props: { paused?: boolean; time: string; warning?: string; ref?: (element: HTMLDivElement) => void }) {
  return (
    <div class="live-card" ref={(element) => props.ref?.(element)} data-paused={props.paused ? "" : undefined}>
      <p class="prop-live-head">
        <span class="prop-live-dot" aria-hidden="true" />
        <strong>{props.paused ? "En pause" : "Enregistrement"}</strong>
        <time>{props.time}</time>
      </p>
      <Show when={props.paused}>
        <p class="prop-live-still">Rien n'est enregistré.</p>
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
