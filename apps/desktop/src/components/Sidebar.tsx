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

interface SidebarProps {
  query: string;
  onQuery: (value: string) => void;
  liveMeeting: string | null;
  rows: MeetingRow[];
  selected: string | null;
  onSelect: (id: string) => void;
  warning: Warning | null;
  error: string | null;
}

export function Sidebar(props: SidebarProps) {
  return (
    <nav class="sidebar" aria-label="Meetings">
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
      <ul class="meetings">
        <For each={props.rows} fallback={<li class="empty">{props.query.trim() ? "No meetings found" : "No meetings yet"}</li>}>
          {(meeting) => (
            <li>
              <Button
                class="meeting"
                data-variant="ghost"
                data-selected={props.selected === meeting.id ? "" : undefined}
                onClick={() => props.onSelect(meeting.id)}
              >
                <span class="meeting-id">{meeting.label}</span>
                <span class="meeting-snippet">{meeting.detail}</span>
              </Button>
            </li>
          )}
        </For>
      </ul>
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
    </nav>
  );
}
