import { createToaster, Toast, ToastAction, ToastClose, ToastDescription, ToastRegion, ToastTitle } from "@ui-sdk/solid/toast";
import type { JSX } from "@solidjs/web";
import { createSignal, onCleanup, Show } from "solid-js";
import { t } from "../i18n";
import { byImportance, type Problem, type Tone } from "../rules/problems";
import { Icon, type IconName } from "./Icon";

/** An error or a warning stays until closed; what only informs leaves by itself, paused on hover and focus. */
const DURATION: Record<Tone, number> = { error: Infinity, warning: Infinity, success: 5000, info: 8000 };
const MARKS: Record<Tone, IconName> = { error: "octagon-alert", warning: "triangle-alert", success: "check", info: "info" };

const messages = createToaster<JSX.Element>();
const queued = messages.toasts;
// The region shows the queue's head: the most important, or the one the keyboard is on, which a newcomer
// must not take away.
messages.toasts = () =>
  byImportance(queued(), document.activeElement?.closest<HTMLElement>(".messages [data-message]")?.dataset.message);

interface Message {
  /** A message with the id of one still shown replaces it instead of stacking. */
  id: string;
  tone: Tone;
  title: string;
  text: string;
  /** The raw message, folded under "Détails". */
  details?: string | null;
  action?: { label: string; onAction: () => unknown };
}

export function showMessage({ id, tone, title, text, details, action }: Message) {
  messages({ id, type: tone, duration: DURATION[tone], title, description: text, data: details, action });
}

/** A problem as a message: what happened, what to do, an optional way there and the raw message. */
export function showProblem(problem: Problem, onAction?: () => void) {
  const words = t().problems[problem.id];
  showMessage({
    id: `problem-${problem.id}`,
    tone: problem.tone,
    title: words.title,
    text: words.text,
    details: problem.details,
    action:
      problem.action === "ai-settings" && onAction ? { label: t().problems.openAiSettings, onAction } : undefined,
  });
}

// A press on a message's button leaves the focus, and the caret, where they were.
const keepFocus = (event: MouseEvent) => event.preventDefault();

/** How much of the window the messages take, for the pages that must stay clear of them. */
function measure(region: HTMLElement) {
  const observer = new ResizeObserver(() =>
    document.documentElement.style.setProperty(
      "--messages-height",
      region.offsetHeight ? `${region.offsetHeight + 16}px` : "0px",
    ),
  );
  observer.observe(region);
}

/** The main window's messages: one card, and a button that shows the others. */
export function AppToasts() {
  const [ids, setIds] = createSignal<string[]>([]);
  const [open, setOpen] = createSignal(false);
  onCleanup(
    messages.subscribe(() => {
      const next = messages.toasts().map((message) => message.id);
      setIds(next);
      if (next.length < 2) setOpen(false);
    }),
  );
  return (
    <ToastRegion
      class="messages"
      ref={measure}
      toaster={messages}
      align="end"
      maxVisible={open() ? ids().length : 1}
      data-open={open() ? "" : undefined}
      aria-label={t().messages.label}
      pendingAnnouncement={t().ai.loading}
    >
      {(message) => (
        <Toast data-message={message.id}>
          <span class="message-mark">
            <Icon name={MARKS[message.type as Tone]} size={18} />
          </span>
          <div class="message-body">
            <ToastTitle>
              <span class="sr-only">{t().messages.states[message.type as Tone]}</span>
              {message.title}
            </ToastTitle>
            <ToastDescription />
            <Show when={message.data as string | null | undefined}>
              {(details) => (
                <details>
                  <summary>{t().problems.details}</summary>
                  <code>{details()}</code>
                </details>
              )}
            </Show>
            <Show when={message.action}>
              <ToastAction onMouseDown={keepFocus} />
            </Show>
          </div>
          <ToastClose class="icon-button message-close" aria-label={t().meeting.closeToast} onMouseDown={keepFocus}>
            <Icon name="x" />
          </ToastClose>
          <Show when={message.id === ids()[0] && ids().length > 1}>
            <button
              type="button"
              class="message-more"
              aria-expanded={open() ? "true" : "false"}
              onMouseDown={keepFocus}
              onClick={() => setOpen(!open())}
            >
              {open() ? t().messages.less : t().messages.more(ids().length - 1)}
            </button>
          </Show>
        </Toast>
      )}
    </ToastRegion>
  );
}
