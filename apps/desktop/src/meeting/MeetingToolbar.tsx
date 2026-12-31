import type { JSX } from "@solidjs/web";
import { Show } from "solid-js";
import { Button, ICON_BUTTON } from "../components/Button";
import { Icon } from "../components/Icon";
import { Menu, MenuContent, MenuTrigger } from "../components/Menu";
import { TabsList, TabsTab } from "../components/Tabs";
import { t } from "../i18n";
import { FOLLOW_UP_ACTIONS } from "../ipc";

/**
 * The sections of a meeting and what can be done with it, on the line of the window's lights (y 32). The page
 * scrolls under it, so it is opaque, but it takes no clicks: the title bar under it still drags the window.
 * With the sidebar hidden, it starts after the buttons at the top left.
 */
export function MeetingToolbar(props: {
  /** The heading has passed under it: a hairline shows. */
  scrolled: boolean;
  waitingCards: number;
  /** Not set while the call is recorded: there is nothing to export or delete yet. */
  actions?: { onExport: () => void; onMenu: (value: string) => void };
  /** The entries of the menu. */
  children?: JSX.Element;
}) {
  return (
    <div
      class="toolbar pointer-events-none sticky -top-16 z-3 -mx-10 -mt-16 flex h-16 flex-none items-center justify-between gap-2 border-b border-transparent bg-surface-canvas px-8.5 *:pointer-events-auto data-scrolled:border-border-hairline max-[1024px]:-mx-7 max-[1024px]:px-5 in-[.layout[data-collapsed]:not([data-live])]:pl-[calc(var(--lights-end)+232px)]"
      data-scrolled={props.scrolled ? "" : undefined}
    >
      <TabsList aria-label={t().meeting.sections}>
        <TabsTab value="notes">{t().meeting.notes}</TabsTab>
        <TabsTab value="transcription">{t().meeting.transcription}</TabsTab>
        <Show when={FOLLOW_UP_ACTIONS}>
          <TabsTab value="actions">{t().meeting.actionsTab(props.waitingCards)}</TabsTab>
        </Show>
      </TabsList>
      <Show when={props.actions}>
        {(actions) => (
          <span class="flex items-center gap-2">
            <Button onClick={() => actions().onExport()}>
              <Icon name="share" />
              {t().meeting.exporter}
            </Button>
            <Menu onAction={(value) => actions().onMenu(value as string)}>
              <MenuTrigger class={ICON_BUTTON} aria-label={t().meeting.actions}>
                <Icon name="ellipsis" size={18} />
              </MenuTrigger>
              <MenuContent>{props.children}</MenuContent>
            </Menu>
          </span>
        )}
      </Show>
    </div>
  );
}
