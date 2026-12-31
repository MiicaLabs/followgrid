import { Button } from "@ui-sdk/solid/button";
import type { JSX } from "@solidjs/web";
import { createEffect, For, Show } from "solid-js";
import { t } from "../i18n";
import type { Piece } from "./snippet";
import { clock } from "../rules/time";
import { Icon } from "../components/Icon";

export interface MeetingRow {
  id: string;
  label: string;
  /** The start time at the right of the title. */
  time?: string;
  /** The second line, or the passage a search found. */
  detail: string | Piece[];
  /** The meeting is being recorded. */
  recording?: boolean;
  /** Progress of the three preparation steps, 0 to 1 each, while the meeting is prepared. */
  preparing?: [number, number, number];
}

/** Rows under one day heading; a null label means no heading (search results). */
export interface MeetingGroup {
  label: string | null;
  rows: MeetingRow[];
}

/** Where the data goes, as Settings > Informations says it. */
export type PrivacyMode = "local" | "cloud-summary" | "cloud-speech";

/** The start button and, while a call is recorded, its state and controls. */
interface RecordProps {
  liveMeeting: string | null;
  livePaused: boolean;
  liveElapsedMs: number;
  /** A sound that no longer reaches the recording. */
  liveWarning: string | null;
  onTogglePause: () => void;
  onStop: () => void;
  onSelect: (id: string) => void;
  onNewRecording: () => void;
  /** The page shows its own start button. */
  noStart?: boolean;
}

interface SidebarProps extends RecordProps {
  query: string;
  onQuery: (value: string) => void;
  searchOpen: boolean;
  onToggleSearch: () => void;
  groups: MeetingGroup[];
  /** Nothing has been read yet, so an empty list says nothing. */
  pending?: boolean;
  /** Set when the meetings could not be read: reads them again. */
  onRetryList?: () => void;
  /** Set when the search failed: runs it again. */
  onRetrySearch?: () => void;
  selected: string | null;
  /** Cards waiting for a decision, across meetings. */
  waiting: number;
  onOpenWaiting: () => void;
  /** The page of waiting cards is on screen. */
  queueOpen?: boolean;
  onCollapse: () => void;
  settingsOpen: boolean;
  onOpenSettings: () => void;
}

/** ⌘ on macOS, Ctrl elsewhere. */
export const modifierKey = () => (document.documentElement.dataset.os === "macos" ? "⌘" : "Ctrl+");

/** The logo, the name, Rechercher and the sidebar toggle: the sidebar header, and the top left corner while it is hidden. */
export function SidebarToggles(props: {
  class: string;
  collapsed: boolean;
  onSearch: () => void;
  onToggle: () => void;
  children?: JSX.Element;
}) {
  return (
    <div class={props.class} data-tauri-drag-region>
      <p class="brand">
        <span class="brand-mark" aria-hidden="true">
          <Icon name="audio-lines" size={15} />
        </span>
        Followgrid
      </p>
      <button
        type="button"
        class="icon-button"
        aria-label={t().sidebar.searchEntry}
        title={`${t().sidebar.searchEntry} (${modifierKey()}K)`}
        onClick={props.onSearch}
      >
        <Icon name="search" />
      </button>
      <button
        type="button"
        class="icon-button sidebar-toggle"
        aria-label={props.collapsed ? t().sidebar.expand : t().sidebar.collapse}
        // A click leaves the focus, and the caret, where it was.
        onMouseDown={(event) => event.preventDefault()}
        onClick={props.onToggle}
      >
        <Icon name="panel-left" />
      </button>
      {props.children}
    </div>
  );
}

/** In the sidebar, or at the top of the window while the sidebar is hidden. */
export function RecordControls(props: RecordProps) {
  let box!: HTMLDivElement;
  // Starting and stopping replace the pressed button: a keyboard user goes on from what took its place,
  // unless they have moved elsewhere while the command ran.
  let keyboard = false;
  const pressed = (event: MouseEvent, run: () => void) => {
    keyboard = event.detail === 0;
    run();
  };
  createEffect(
    () => props.liveMeeting !== null,
    () => {
      if (!keyboard) return;
      keyboard = false;
      setTimeout(() => {
        if (document.activeElement === document.body) box.querySelector<HTMLElement>(".new-recording, .live-head")?.focus();
      });
    },
  );
  return (
    <div class="record-controls" ref={(element) => (box = element)}>
      {/* The live card takes the start button's place: only one call is recorded at a time. */}
      <Show
        when={props.liveMeeting}
        fallback={
          <Show when={!props.noStart}>
            <Button class="new-recording" data-variant="solid" onClick={(event: MouseEvent) => pressed(event, props.onNewRecording)}>
              <span class="rec-dot" aria-hidden="true" />
              {t().sidebar.newRecording}
            </Button>
          </Show>
        }
      >
        {(id) => (
          <div class="live-card" data-paused={props.livePaused ? "" : undefined}>
            <Button class="live-head" data-variant="ghost" title={t().actions.openMeeting} onClick={() => props.onSelect(id())}>
              <span class="live-dot" aria-hidden="true" />
              <strong>{props.livePaused ? t().popover.paused : t().popover.recording}</strong>
              <time>{clock(props.liveElapsedMs)}</time>
            </Button>
            <Show when={props.livePaused}>
              <p class="live-still">{t().popover.notRecorded}</p>
            </Show>
            <Show when={props.liveWarning}>
              {(message) => (
                <p class="live-warning" role="alert">
                  <Icon name="triangle-alert" size={14} />
                  {message()}
                </p>
              )}
            </Show>
            {/* The same two buttons in both states, so the pressed one keeps the focus. */}
            <div class="live-controls">
              <Button data-variant={props.livePaused ? "solid" : undefined} onClick={props.onTogglePause}>
                {props.livePaused ? t().sidebar.resume : t().sidebar.pause}
              </Button>
              <Button
                data-variant={props.livePaused ? undefined : "solid"}
                onClick={(event: MouseEvent) => pressed(event, props.onStop)}
              >
                {t().popover.stopShort}
              </Button>
            </div>
          </div>
        )}
      </Show>
    </div>
  );
}

/** The meetings could not be read or searched: not the same thing as having none. */
export function ListFailure(props: { class?: string; text?: string; onRetry: () => void }) {
  return (
    <div class={`list-failure ${props.class ?? ""}`}>
      <p role="alert">{props.text ?? t().sidebar.unreadable}</p>
      <Button data-size="sm" onClick={props.onRetry}>
        {t().popover.retry}
      </Button>
    </div>
  );
}

/** The passage a search found: the matching words in bold. */
function Detail(props: { detail: string | Piece[] }) {
  const pieces = () => (typeof props.detail === "string" ? null : props.detail);
  return (
    <Show when={pieces()} fallback={<span class="meeting-snippet">{props.detail as string}</span>}>
      {(found) => (
        <span class="meeting-snippet" data-search>
          <For each={found()}>{(piece) => (piece.match ? <strong>{piece.text}</strong> : piece.text)}</For>
        </span>
      )}
    </Show>
  );
}

export function Sidebar(props: SidebarProps) {
  const searching = () => props.searchOpen || props.query !== "";
  // Nothing waiting: the entry leaves, unless its page is the one open. A search keeps the field to itself.
  const queueEntry = () => !searching() && (props.waiting > 0 || props.queueOpen);
  return (
    <nav class="sidebar" aria-label={t().sidebar.meetings}>
      <SidebarToggles class="sidebar-top" collapsed={false} onSearch={props.onToggleSearch} onToggle={props.onCollapse} />
      <RecordControls {...props} />
      <Show when={searching() || queueEntry()}>
      <div class="nav-entries">
        {/* Rechercher in the header opens the field here; Escape closes it. */}
        <Show when={searching()}>
          <div class="nav-entry nav-search">
            <Icon name="search" />
            <input
              type="search"
              class="nav-search-input"
              aria-label={t().sidebar.search}
              placeholder={t().sidebar.searchEntry}
              value={props.query}
              onInput={(event) => props.onQuery(event.currentTarget.value)}
              onKeyDown={(event) => event.key === "Escape" && props.onToggleSearch()}
            />
            <kbd class="kbd">{modifierKey()}K</kbd>
          </div>
        </Show>
        <Show when={queueEntry()}>
          <Button
            class="nav-entry"
            data-variant="ghost"
            data-selected={props.queueOpen ? "" : undefined}
            aria-current={props.queueOpen ? "page" : undefined}
            onClick={props.onOpenWaiting}
          >
            <span class="nav-label">{t().sidebar.actionsToReview}</span>
            <Show when={props.waiting > 0}>
              <span class="count">{props.waiting}</span>
            </Show>
          </Button>
        </Show>
      </div>
      </Show>
      <div class="meetings-scroll">
        <Show when={props.onRetryList}>{(retry) => <ListFailure onRetry={retry()} />}</Show>
        <Show when={props.onRetrySearch}>
          {(retry) => <ListFailure text={t().failures.search} onRetry={retry()} />}
        </Show>
        <For
          each={props.groups}
          fallback={
            <Show when={!props.pending && !props.onRetryList && !props.onRetrySearch}>
              <p class="empty">{props.query.trim() ? t().sidebar.noneFound : t().sidebar.none}</p>
            </Show>
          }
        >
          {(group) => (
            <section class="day-group">
              <Show when={group.label}>{(label) => <h2 class="day-heading">{label()}</h2>}</Show>
              <ul class="meetings">
                <For each={group.rows}>
                  {(meeting) => (
                    <li>
                      <Button
                        class="meeting"
                        data-variant="ghost"
                        data-selected={props.selected === meeting.id ? "" : undefined}
                        data-state={meeting.recording ? "recording" : meeting.preparing ? "preparing" : undefined}
                        aria-current={props.selected === meeting.id ? "true" : undefined}
                        onClick={() => props.onSelect(meeting.id)}
                      >
                        <span class="meeting-top">
                          <span class="meeting-id">{meeting.label}</span>
                          <Show when={meeting.time}>{(time) => <span class="meeting-time">{time()}</span>}</Show>
                        </span>
                        <Detail detail={meeting.detail} />
                        <Show when={meeting.preparing}>
                          {(steps) => (
                            <span class="prep-bar" aria-hidden="true">
                              <For each={steps()}>{(fill) => <span style={{ "--fill": `${fill * 100}%` }} />}</For>
                            </span>
                          )}
                        </Show>
                      </Button>
                    </li>
                  )}
                </For>
              </ul>
            </section>
          )}
        </For>
      </div>
      <div class="sidebar-foot">
        <hr class="sidebar-rule" />
        <Button
          class="nav-entry"
          data-variant="ghost"
          data-selected={props.settingsOpen ? "" : undefined}
          aria-current={props.settingsOpen ? "page" : undefined}
          onClick={props.onOpenSettings}
        >
          <span class="nav-label">{t().sidebar.settings}</span>
          <kbd class="kbd">{modifierKey()},</kbd>
        </Button>
      </div>
    </nav>
  );
}
