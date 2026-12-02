import { Button } from "@ui-sdk/solid/button";
import { Input } from "@ui-sdk/solid/input";
import { For, Show } from "solid-js";
import type { Warning } from "@followgrid/protocol-ts";
import { t } from "../i18n";
import { warningText } from "../warnings";

export interface MeetingRow {
  id: string;
  label: string;
  detail: string;
}

/** Rows under one day heading; a null label means no heading (search results). */
export interface MeetingGroup {
  label: string | null;
  rows: MeetingRow[];
}

interface SidebarProps {
  query: string;
  onQuery: (value: string) => void;
  liveMeeting: string | null;
  livePaused: boolean;
  onTogglePause: () => void;
  onStop: () => void;
  groups: MeetingGroup[];
  selected: string | null;
  onSelect: (id: string) => void;
  onNewRecording: () => void;
  settingsOpen: boolean;
  onOpenSettings: () => void;
  warning: Warning | null;
  error: string | null;
}

export function Sidebar(props: SidebarProps) {
  return (
    <nav class="sidebar" aria-label={t().sidebar.meetings}>
      <Button
        class="new-recording"
        data-variant="solid"
        disabled={props.liveMeeting !== null}
        onClick={props.onNewRecording}
      >
        {t().sidebar.newRecording}
      </Button>
      <Input
        type="search"
        aria-label={t().sidebar.search}
        placeholder={t().sidebar.search}
        value={props.query}
        onValueChange={props.onQuery}
      />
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
                {props.livePaused ? t().popover.resume : t().popover.pause}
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
                        aria-current={props.selected === meeting.id ? "true" : undefined}
                        onClick={() => props.onSelect(meeting.id)}
                      >
                        <span class="meeting-id">{meeting.label}</span>
                        <span class="meeting-snippet">{meeting.detail}</span>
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
          <p class="notice" role="status">
            {warningText(current())}
          </p>
        )}
      </Show>
      <Show when={props.error}>
        {(message) => (
          <p class="notice" role="alert">
            {message()}
          </p>
        )}
      </Show>
      <Button
        class="settings-entry"
        data-variant="ghost"
        data-selected={props.settingsOpen ? "" : undefined}
        aria-current={props.settingsOpen ? "page" : undefined}
        onClick={props.onOpenSettings}
      >
        {t().sidebar.settings}
      </Button>
    </nav>
  );
}
