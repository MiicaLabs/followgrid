import { Show } from "solid-js";
import type { MeetingDto } from "@followgrid/protocol-ts";
import { Button } from "../components/Button";
import { EmptyPage } from "../components/EmptyPage";
import { t } from "../i18n";
import { displayTitle } from "../rules/format";

/** No meeting is open: what the search missed, or the way back to the latest one. */
export function Home(props: {
  noneFound: boolean;
  latest: MeetingDto | undefined;
  /** The list of meetings is not on screen. */
  sidebarHidden: boolean;
  onClearSearch: () => void;
  onOpen: (id: string) => void;
}) {
  return (
    <Show
      when={!props.noneFound}
      fallback={
        <EmptyPage art="search" title={t().sidebar.noneFound} text={t().meeting.noneFound}>
          <Button onClick={props.onClearSearch}>{t().meeting.clearSearch}</Button>
        </EmptyPage>
      }
    >
      <Show when={props.latest} fallback={<p class="empty text-text-secondary">{t().meeting.select}</p>}>
        {(latest) => (
          <EmptyPage art="home" text={props.sidebarHidden ? t().meeting.resumeHidden : t().meeting.resume}>
            <Button onClick={() => props.onOpen(latest().id)}>
              <span class="min-w-0 truncate">
                {t().meeting.openLatest(displayTitle(latest().title, latest().started_at_ms))}
              </span>
            </Button>
          </EmptyPage>
        )}
      </Show>
    </Show>
  );
}
