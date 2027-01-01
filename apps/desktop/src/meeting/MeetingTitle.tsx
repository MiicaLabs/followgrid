import { createEffect, createSignal, Show, untrack } from "solid-js";
import type { MeetingDto } from "@followgrid/protocol-ts";
import { ICON_BUTTON } from "../components/Button";
import { Input } from "../components/Field";
import { Icon } from "../components/Icon";
import { t } from "../i18n";
import { renameMeeting } from "../ipc";
import { titleOnDay } from "../rules/format";

interface MeetingTitleProps {
  meetingId: string;
  title: string;
  /** `null` when the meeting is not in the recent list. */
  meeting: MeetingDto | null;
  /** One quiet line, while the call is recorded. */
  compact?: boolean;
  /** The title is being edited, from its pencil or from the menu. */
  renaming: boolean;
  onRenaming: (renaming: boolean) => void;
  onFailure: (failure: unknown) => void;
}

/** The title of the page, edited in place; the list refreshes once the daemon announces the change. */
export function MeetingTitle(props: MeetingTitleProps) {
  const [draft, setDraft] = createSignal(untrack(() => props.title));
  createEffect(
    () => props.title,
    (title) => {
      setDraft(title);
    },
  );
  const rename = async () => {
    props.onRenaming(false);
    const title = draft().trim();
    if (title === "" || title === props.title) {
      setDraft(props.title);
      return;
    }
    try {
      await renameMeeting(props.meetingId, title);
    } catch (failure) {
      setDraft(props.title);
      props.onFailure(failure);
    }
  };

  return (
    <div class={`title-row text-balance ${props.compact ? "text-text-muted" : "text-title"}`}>
      <Show
        when={props.renaming}
        fallback={
          <>
            <h1 class={`inline wrap-anywhere ${props.compact ? "text-base" : "text-title"}`}>
              {props.meeting ? titleOnDay(props.meeting) : props.title}
            </h1>{" "}
            <button
              type="button"
              class={`${ICON_BUTTON} align-middle`}
              aria-label={t().meeting.rename}
              onClick={() => props.onRenaming(true)}
            >
              <Icon name="pencil" />
            </button>
          </>
        }
      >
        <h1>
          <Input
            class={`title-input px-1.75! ${
              props.compact ? "h-9! w-80 max-w-full text-center" : "-ml-2 h-13! w-[calc(100%+16px)] text-title!"
            }`}
            type="text"
            aria-label={t().meeting.titleLabel}
            value={draft()}
            maxlength={200}
            ref={(field) => setTimeout(() => (field.focus(), field.select()))}
            onValueChange={setDraft}
            onBlur={() => void rename()}
            onKeyDown={(event) => {
              if (event.key !== "Enter" && event.key !== "Escape") return;
              if (event.key === "Escape") setDraft(props.title);
              const row = event.currentTarget.closest(".title-row");
              event.currentTarget.blur();
              // Back to the button that opened the field.
              setTimeout(() => row?.querySelector<HTMLElement>(".icon-button")?.focus());
            }}
          />
        </h1>
      </Show>
    </div>
  );
}
