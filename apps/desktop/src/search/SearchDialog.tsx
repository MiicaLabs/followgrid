import { Dialog, DialogBackdrop, DialogClose, DialogContent, DialogTitle } from "@ui-sdk/solid/dialog";
import { For, Show } from "solid-js";
import { ICON_BUTTON } from "../components/Button";
import { DIALOG } from "../components/dialog";
import { Input } from "../components/Field";
import { Icon } from "../components/Icon";
import { RetryRow } from "../components/RetryRow";
import { t } from "../i18n";
import { paddedClock } from "../rules/time";
import type { FoundRow } from "./foundRows";
import type { Piece } from "./snippet";

/** What was found, the matching words in bold. */
function Detail(props: { detail: string | Piece[] }) {
  return (
    <Show when={typeof props.detail !== "string"} fallback={props.detail as string}>
      <For each={props.detail as Piece[]}>
        {(piece) => (piece.match ? <strong class="text-control text-text-primary">{piece.text}</strong> : piece.text)}
      </For>
    </Show>
  );
}

/** The search of the meetings, over the page. Before anything is typed, it lists the latest ones. */
export function SearchDialog(props: {
  open: boolean;
  query: string;
  /** null while the first answer is on its way. */
  rows: FoundRow[] | null;
  /** Set when the search failed: runs it again. */
  onRetry?: () => void;
  onQuery: (value: string) => void;
  onOpen: (row: FoundRow) => void;
  onClose: () => void;
}) {
  return (
    <Dialog open={props.open} onOpenChange={(open) => !open && props.onClose()}>
      <DialogBackdrop />
      <DialogContent
        class={`${DIALOG} mt-15 max-h-[calc(100dvh-120px)] w-[min(620px,calc(100vw-48px))] gap-2.5 overflow-hidden p-4.5`}
        initialFocus="[role=dialog] input[type=search]"
      >
        <DialogTitle class="sr-only">{t().sidebar.search}</DialogTitle>
        <div class="flex items-center gap-2">
          <Input
            type="search"
            class="min-w-0 flex-1 [&::-webkit-search-cancel-button]:hidden"
            aria-label={t().sidebar.search}
            placeholder={t().search.placeholder}
            value={props.query}
            onInput={(event: InputEvent) => props.onQuery((event.currentTarget as HTMLInputElement).value)}
          />
          <DialogClose class={ICON_BUTTON} aria-label={t().search.close}>
            <Icon name="x" size={18} />
          </DialogClose>
        </div>
        <Show
          when={!props.onRetry}
          fallback={<RetryRow class="px-3.5 py-2.5" text={t().failures.search} onRetry={() => props.onRetry?.()} />}
        >
          <Show when={props.rows}>
            {(rows) => (
              <Show
                when={rows().length > 0}
                fallback={
                  <p class="px-3.5 py-2.5" role="status">
                    {props.query.trim() ? t().meeting.noneFound : t().sidebar.none}
                  </p>
                }
              >
                <ul class="m-0 flex min-h-0 list-none flex-col overflow-y-auto p-0">
                  <For each={rows()}>
                    {(row) => (
                      <li>
                        <button
                          type="button"
                          class="block w-full cursor-default rounded-control border-0 bg-transparent px-3.5 py-2.5 text-left font-inter wrap-anywhere text-text-primary hover:bg-surface-sunken"
                          onClick={() => props.onOpen(row)}
                        >
                          <span class="block text-label">{row.title}</span>
                          <span class="text-meta text-text-muted">
                            <Detail detail={row.detail} />
                            <Show when={row.atMs !== null}> {paddedClock(row.atMs!)}</Show>
                          </span>
                        </button>
                      </li>
                    )}
                  </For>
                </ul>
              </Show>
            )}
          </Show>
        </Show>
      </DialogContent>
    </Dialog>
  );
}
