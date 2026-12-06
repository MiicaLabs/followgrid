import { Button } from "@ui-sdk/solid/button";
import { For, Show } from "solid-js";
import type { Warning } from "@followgrid/protocol-ts";
import { t } from "../i18n";
import { Icon } from "./Icon";
import { Notice } from "./Notice";
import { warningText } from "../warnings";

export interface MeetingRow {
  id: string;
  label: string;
  /** The start time at the right of the title. */
  time?: string;
  /** The second line. */
  detail: string;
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

/** What the footer says about where the data goes. */
export type PrivacyMode = "local" | "cloud-summary" | "cloud-speech";

interface SidebarProps {
  query: string;
  onQuery: (value: string) => void;
  searchOpen: boolean;
  onToggleSearch: () => void;
  liveMeeting: string | null;
  livePaused: boolean;
  onTogglePause: () => void;
  onStop: () => void;
  groups: MeetingGroup[];
  selected: string | null;
  onSelect: (id: string) => void;
  onNewRecording: () => void;
  /** Cards waiting for a decision, across meetings. */
  waiting: number;
  onOpenWaiting: () => void;
  onCollapse: () => void;
  settingsOpen: boolean;
  onOpenSettings: () => void;
  mode: PrivacyMode;
  warning: Warning | null;
  error: string | null;
}

const MODE_TEXT = {
  local: () => t().sidebar.modeLocal,
  "cloud-summary": () => t().sidebar.modeCloudSummary,
  "cloud-speech": () => t().sidebar.modeCloudSpeech,
} as const;

/** ⌘ on macOS, Ctrl elsewhere. */
export const modifierKey = () => (document.documentElement.dataset.os === "macos" ? "⌘" : "Ctrl+");

export function Sidebar(props: SidebarProps) {
  return (
    <nav class="sidebar" aria-label={t().sidebar.meetings}>
      <div class="sidebar-top">
        <button type="button" class="icon-button" aria-label={t().sidebar.collapse} onClick={props.onCollapse}>
          <Icon name="panel-left" />
        </button>
      </div>
      <Button
        class="new-recording"
        data-variant="solid"
        disabled={props.liveMeeting !== null}
        onClick={props.onNewRecording}
      >
        <span class="rec-dot" aria-hidden="true" />
        {t().sidebar.newRecording}
      </Button>
      <div class="nav-entries">
        {/* The row turns into the field in place; Escape gives the row back. */}
        <Show
          when={props.searchOpen || props.query !== ""}
          fallback={
            <Button class="nav-entry" data-variant="ghost" onClick={props.onToggleSearch}>
              <Icon name="search" />
              <span class="nav-label">{t().sidebar.searchEntry}</span>
              <kbd class="kbd">{modifierKey()}K</kbd>
            </Button>
          }
        >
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
        <Button class="nav-entry" data-variant="ghost" disabled={props.waiting === 0} onClick={props.onOpenWaiting}>
          <Icon name="square-check" />
          <span class="nav-label">{t().sidebar.actionsToReview}</span>
          <Show when={props.waiting > 0}>
            <kbd class="kbd">{props.waiting}</kbd>
          </Show>
        </Button>
      </div>
      <Show when={props.liveMeeting}>
        {(id) => (
          <div class="live-card">
            <Button class="meeting live" data-variant="ghost" onClick={() => props.onSelect(id())}>
              <span class="rec" data-paused={props.livePaused ? "" : undefined}>
                {props.livePaused ? t().popover.paused : "REC"}
              </span>
              {t().sidebar.recordingInProgress}
            </Button>
            <div class="live-controls">
              <Button data-variant="ghost" onClick={props.onTogglePause}>
                {props.livePaused ? t().sidebar.resume : t().sidebar.pause}
              </Button>
              <Button data-variant="solid" onClick={props.onStop}>
                {t().popover.stopShort}
              </Button>
            </div>
          </div>
        )}
      </Show>
      <div class="meetings-scroll">
        <For each={props.groups} fallback={<p class="empty">{props.query.trim() ? t().sidebar.noneFound : t().sidebar.none}</p>}>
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
                        <span class="meeting-snippet">{meeting.detail}</span>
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
      <Show when={props.warning}>
        {(current) => (
          <Notice role="status">{warningText(current())}</Notice>
        )}
      </Show>
      <Show when={props.error}>
        {(message) => (
          <Notice role="alert">{message()}</Notice>
        )}
      </Show>
      <div class="sidebar-foot">
        <hr class="sidebar-rule" />
        <Button
          class="nav-entry"
          data-variant="ghost"
          data-selected={props.settingsOpen ? "" : undefined}
          aria-current={props.settingsOpen ? "page" : undefined}
          onClick={props.onOpenSettings}
        >
          <Icon name="sliders-horizontal" />
          <span class="nav-label">{t().sidebar.settings}</span>
          <kbd class="kbd">{modifierKey()},</kbd>
        </Button>
        <p class="privacy-mode">
          <Icon name="shield-check" size={14} />
          {MODE_TEXT[props.mode]()}
        </p>
      </div>
    </nav>
  );
}
