import { createToaster, Toast, ToastAction, ToastClose, ToastDescription, ToastRegion, ToastTitle } from "@ui-sdk/solid/toast";
import type { JSX } from "@solidjs/web";
import { createSignal, onCleanup, Show } from "solid-js";
import { t } from "../i18n";
import { byImportance, type Problem, type Tone } from "../rules/problems";
import { Icon, type IconName } from "./Icon";

/** An error or a warning stays until closed; what only informs leaves by itself, paused on hover and focus. */
const DURATION: Record<Tone, number> = { error: Infinity, warning: Infinity, success: 5000, info: 8000 };
const MARKS: Record<Tone, IconName> = { error: "octagon-alert", warning: "triangle-alert", success: "check", info: "info" };

/** Above the player and the welcome screen's button; at the bottom while a dialog is open, which makes room. The
    list reads from top to bottom, the most important first; open, it scrolls when the cards outgrow the window,
    and 100px keeps the top card in it above the player. */
const REGION =
  "m-4 w-[400px] [&_[data-slot=toast-list]]:flex-col [&[data-open]_[data-slot=toast-list]]:max-h-[calc(100vh-100px)] " +
  "[&[data-open]_[data-slot=toast-list]]:overflow-y-auto [:root:has(.player-dock)_&]:bottom-17 " +
  "[:root:has(.welcome-foot)_&]:bottom-14 [:root:has([role$=dialog][data-open])_&]:bottom-0!";

/** Black, with a white focus line. It fades in; one that leaves does not push the next one around. */
const CARD =
  "grid flex-none grid-cols-[20px_minmax(0,1fr)_28px] items-center gap-x-3 gap-y-0 rounded-group border-0 bg-text-primary " +
  "py-3.5 pr-2.5 pl-4.5 text-item text-text-inverse shadow-none transition-[opacity,translate] motion-reduce:transition-none " +
  "data-starting-style:translate-y-1 data-starting-style:opacity-0 [&_:focus-visible]:outline-text-inverse";

const messages = createToaster<JSX.Element>();
const queued = messages.toasts;
// The region shows the queue's head: the most important, or the one the keyboard is on, which a newcomer
// must not take away.
messages.toasts = () =>
  byImportance(queued(), document.activeElement?.closest<HTMLElement>("[data-message]")?.dataset.message);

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
      class={REGION}
      ref={measure}
      toaster={messages}
      align="end"
      maxVisible={open() ? ids().length : 1}
      data-open={open() ? "" : undefined}
      aria-label={t().messages.label}
      pendingAnnouncement={t().ai.loading}
    >
      {(message) => (
        <Toast class={CARD} data-message={message.id}>
          <Icon name={MARKS[message.type as Tone]} size={20} />
          {/* The action sits at the end of the text, or under it when the two do not fit side by side. */}
          <div class="flex min-w-0 flex-wrap items-center gap-x-4 gap-y-1 wrap-anywhere">
            <div class="flex min-w-0 flex-1 basis-45 flex-col items-start">
              <ToastTitle class="text-label">
                <span class="sr-only">{t().messages.states[message.type as Tone]}</span>
                {message.title}
              </ToastTitle>
              <ToastDescription class="order-none text-item text-inherit" />
              <Show when={message.data as string | null | undefined}>
                {(details) => (
                  <details class="w-full">
                    <summary class="w-fit cursor-pointer">{t().problems.details}</summary>
                    <code class="mt-1 block max-h-24 overflow-auto rounded-tile bg-primary-hover px-2 py-1.5 text-inherit select-text">{details()}</code>
                  </details>
                )}
              </Show>
            </div>
            <Show when={message.action}>
              <ToastAction
                class="h-7 border-0 bg-transparent p-0 text-label text-inherit underline underline-offset-3 hover:bg-transparent hover:decoration-2"
                onMouseDown={keepFocus}
              />
            </Show>
          </div>
          <ToastClose
            class="inline-grid size-7 cursor-default place-items-center rounded-pill text-inherit hover:bg-primary-hover hover:text-inherit"
            aria-label={t().meeting.closeToast}
            onMouseDown={keepFocus}
          >
            <Icon name="x" />
          </ToastClose>
          <Show when={message.id === ids()[0] && ids().length > 1}>
            <button
              type="button"
              class="col-span-full mt-2.5 cursor-pointer border-0 border-t border-text-secondary bg-transparent pt-2 font-inter text-control text-inherit"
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
