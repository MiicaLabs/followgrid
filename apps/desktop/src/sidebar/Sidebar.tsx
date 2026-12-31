import type { JSX } from "@solidjs/web";
import { For, Show } from "solid-js";
import { Count, Kbd } from "../components/Badge";
import { Button, ICON_BUTTON } from "../components/Button";
import { t } from "../i18n";
import { modifierKey } from "../rules/system";
import { BrandMark, Icon } from "../components/Icon";
import { RecordControls, type RecordProps } from "../recording/RecordControls";
import type { MeetingGroup } from "./meetingGroups";

interface SidebarProps extends RecordProps {
  onSearch: () => void;
  groups: MeetingGroup[];
  /** Nothing has been read yet, so an empty list says nothing. */
  pending?: boolean;
  /** Set when the meetings could not be read: reads them again. */
  onRetryList?: () => void;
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
        <BrandMark />
        Followgrid
      </p>
      <button
        type="button"
        class={ICON_BUTTON}
        aria-label={t().sidebar.searchEntry}
        title={`${t().sidebar.searchEntry} (${modifierKey()}K)`}
        onClick={props.onSearch}
      >
        <Icon name="search" />
      </button>
      <button
        type="button"
        class={`${ICON_BUTTON} sidebar-toggle`}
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

/** The meetings could not be read or searched: not the same thing as having none. */
export function ListFailure(props: { class?: string; onRetry: () => void }) {
  return (
    <div class={`list-failure ${props.class ?? ""}`}>
      <p role="alert">{t().sidebar.unreadable}</p>
      <Button size="sm" onClick={props.onRetry}>
        {t().popover.retry}
      </Button>
    </div>
  );
}

export function Sidebar(props: SidebarProps) {
  // Nothing waiting: the entry leaves, unless its page is the one open.
  const queueEntry = () => props.waiting > 0 || props.queueOpen;
  return (
    <nav class="sidebar" aria-label={t().sidebar.meetings}>
      <SidebarToggles class="sidebar-top" collapsed={false} onSearch={props.onSearch} onToggle={props.onCollapse} />
      <RecordControls {...props} />
      <Show when={queueEntry()}>
      <div class="nav-entries">
          <Button
            class="nav-entry"
            variant="ghost"
            data-selected={props.queueOpen ? "" : undefined}
            aria-current={props.queueOpen ? "page" : undefined}
            onClick={props.onOpenWaiting}
          >
            <span class="nav-label">{t().sidebar.actionsToReview}</span>
            <Show when={props.waiting > 0}>
              <Count>{props.waiting}</Count>
            </Show>
          </Button>
      </div>
      </Show>
      <div class="meetings-scroll">
        <Show when={props.onRetryList}>{(retry) => <ListFailure onRetry={retry()} />}</Show>
        <For
          each={props.groups}
          fallback={
            <Show when={!props.pending && !props.onRetryList}>
              <p class="empty text-text-secondary">{t().sidebar.none}</p>
            </Show>
          }
        >
          {(group) => (
            <section class="day-group">
              <h2 class="day-heading">{group.label}</h2>
              <ul class="meetings">
                <For each={group.rows}>
                  {(meeting) => (
                    <li>
                      <Button
                        class="meeting"
                        variant="ghost"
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
      <div class="sidebar-foot">
        <hr class="sidebar-rule" />
        <Button
          class="nav-entry"
          variant="ghost"
          data-selected={props.settingsOpen ? "" : undefined}
          aria-current={props.settingsOpen ? "page" : undefined}
          onClick={props.onOpenSettings}
        >
          <span class="nav-label">{t().sidebar.settings}</span>
          <Kbd>{modifierKey()},</Kbd>
        </Button>
      </div>
    </nav>
  );
}
