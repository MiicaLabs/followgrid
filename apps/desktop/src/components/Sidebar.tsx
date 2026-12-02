import { Button } from "@ui-sdk/solid/button";
import { Input } from "@ui-sdk/solid/input";
import { For, Show } from "solid-js";
import type { Warning } from "@followgrid/protocol-ts";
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
    <nav class="sidebar" aria-label="Meetings">
      <Button
        class="new-recording"
        data-variant="solid"
        disabled={props.liveMeeting !== null}
        onClick={props.onNewRecording}
      >
        New recording
      </Button>
      <Input
        type="search"
        aria-label="Search meetings"
        placeholder="Search meetings"
        value={props.query}
        onValueChange={props.onQuery}
      />
      <Show when={props.liveMeeting}>
        {(id) => (
          <Button class="meeting live" data-variant="destructive" onClick={() => props.onSelect(id())}>
            <span class="rec">REC</span>
            Recording in progress
          </Button>
        )}
      </Show>
      <div class="meetings-scroll">
        <For each={props.groups} fallback={<p class="empty">{props.query.trim() ? "No meetings found" : "No meetings yet"}</p>}>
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
        Settings
      </Button>
    </nav>
  );
}
