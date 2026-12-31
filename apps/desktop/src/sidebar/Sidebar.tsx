import type { JSX } from "@solidjs/web";
import { For, Show } from "solid-js";
import { Count } from "../components/Badge";
import { Icon, type IconName } from "../components/Icon";
import { RetryRow } from "../components/RetryRow";
import { t } from "../i18n";
import { RecordControls, type RecordProps } from "../recording/RecordControls";
import { modifierKey } from "../rules/system";
import type { MeetingGroup } from "./meetingGroups";
import { MeetingItem } from "./MeetingItem";
import { SidebarHeader } from "./SidebarHeader";

interface SidebarProps extends RecordProps {
  onSearch: () => void;
  groups: MeetingGroup[];
  /** Nothing has been read yet, so an empty list says nothing. */
  pending?: boolean;
  /** Set when the meetings could not be read: reads them again. */
  onRetryList?: () => void;
  selected: string | null;
  /** The row of a transcribed meeting is on screen. */
  onSeen: (id: string) => void;
  /** The page on screen, when it is not a meeting. */
  page: "home" | "queue" | "settings" | null;
  onOpenHome: () => void;
  /** Cards waiting for a decision, across meetings. */
  waiting: number;
  onOpenWaiting: () => void;
  onOpenSettings: () => void;
  onCollapse: () => void;
}

function NavEntry(props: { icon: IconName; label: string; selected: boolean; onClick: () => void; children?: JSX.Element }) {
  return (
    <button
      type="button"
      class="flex h-9.5 w-full flex-none cursor-default items-center gap-3 rounded-group border-0 bg-transparent px-3 text-left font-inter text-label text-text-primary hover:bg-fill-hover data-selected:bg-surface-canvas data-selected:shadow-segment"
      data-selected={props.selected ? "" : undefined}
      aria-current={props.selected ? "page" : undefined}
      onClick={props.onClick}
    >
      <Icon name={props.icon} size={18} />
      <span class="flex-1">{props.label}</span>
      {props.children}
    </button>
  );
}

export function Sidebar(props: SidebarProps) {
  return (
    <nav
      class="sidebar in-[.layout[data-collapsed]]:hidden flex flex-col gap-3.5 overflow-hidden bg-(--material-sidebar-fill) p-3.5 backdrop-(--backdrop-glass)"
      aria-label={t().sidebar.meetings}
    >
      <SidebarHeader onSearch={props.onSearch} onToggle={props.onCollapse} />
      <RecordControls {...props} />
      <div class="flex flex-none flex-col gap-0.5">
        <NavEntry icon="house" label={t().sidebar.home} selected={props.page === "home"} onClick={props.onOpenHome} />
        {/* Nothing waiting: the entry leaves, unless its page is the one open. */}
        <Show when={props.waiting > 0 || props.page === "queue"}>
          <NavEntry
            icon="square-check-big"
            label={t().sidebar.actionsToReview}
            selected={props.page === "queue"}
            onClick={props.onOpenWaiting}
          >
            <Show when={props.waiting > 0}>
              <Count>{props.waiting}</Count>
            </Show>
          </NavEntry>
        </Show>
      </div>
      {/* The last row fades out above the settings instead of being cut through its letters. The sides leave room
          for the shadow of the selected row. */}
      <div class="-mx-1 flex min-h-0 flex-1 flex-col gap-2 overflow-y-auto mask-b-from-[calc(100%-32px)] px-1 pb-6">
        <Show when={props.onRetryList}>
          {(retry) => <RetryRow class="px-3 text-item" text={t().sidebar.unreadable} onRetry={retry()} />}
        </Show>
        <For
          each={props.groups}
          keyed={(group) => group.label}
          fallback={
            <Show when={!props.pending && !props.onRetryList}>
              <p class="px-3 text-item text-text-secondary">{t().sidebar.none}</p>
            </Show>
          }
        >
          {(group) => (
            <section>
              <h2 class="px-3 pt-2.5 pb-1.5 text-caption text-text-muted">{group().label}</h2>
              <ul class="m-0 flex list-none flex-col gap-0.5 p-0">
                <For each={group().rows} keyed={(row) => row.id}>
                  {(row) => (
                    <li>
                      <MeetingItem
                        meeting={row()}
                        selected={props.selected === row().id}
                        onSelect={props.onSelect}
                        onSeen={props.onSeen}
                      />
                    </li>
                  )}
                </For>
              </ul>
            </section>
          )}
        </For>
      </div>
      <NavEntry
        icon="sliders-horizontal"
        label={t().sidebar.settings}
        selected={props.page === "settings"}
        onClick={props.onOpenSettings}
      >
        <kbd class="border-0 bg-transparent p-0 font-inter text-meta text-text-muted">{modifierKey()} ,</kbd>
      </NavEntry>
    </nav>
  );
}
