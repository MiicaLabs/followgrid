import { For, Show } from "solid-js";
import { Notice } from "../components/Notice";
import { t } from "../i18n";
import type { Export } from "./createExport";

const loading = () => <span class="text-text-muted">{t().exportDialog.loading}</span>;

/** The page the preview is written on. The options set the dialog's height; a long preview scrolls inside it. */
const SHEET = "relative m-0 min-h-85 flex-1 overflow-auto rounded-group bg-surface-sunken p-6.5 text-meta [contain:size]";

/** How each kind of line of a PDF or DOCX page looks. */
const LINES: Record<string, string> = {
  title: "text-lead",
  meta: "text-text-muted",
  heading: "pt-3.5 text-control",
  subheading: "pt-2 text-control",
  item: "relative pl-4 before:absolute before:left-1 before:content-['•']",
};

/** What the file will hold: the source for Markdown, a page for PDF and DOCX. A failure takes its place. */
export function ExportPreview(props: { of: Export }) {
  return (
    <Show
      when={props.of.failure()}
      fallback={
        <Show
          when={props.of.format() === "md"}
          fallback={
            <div
              class={`${SHEET} wrap-anywhere`}
              role="group"
              tabindex="0"
              aria-label={t().exportDialog.preview}
              ref={(element) => props.of.setView(element)}
            >
              <Show when={props.of.page()} fallback={loading()}>
                {(lines) => (
                  <For each={lines()}>
                    {(line) => (
                      <p class={LINES[line.kind]} data-kind={line.kind}>
                        {line.text}
                      </p>
                    )}
                  </For>
                )}
              </Show>
            </div>
          }
        >
          <pre
            class={`${SHEET} font-inter whitespace-pre-wrap wrap-anywhere`}
            role="group"
            tabindex="0"
            aria-label={t().exportDialog.preview}
            ref={(element) => props.of.setView(element)}
          >
            <Show when={props.of.source()} fallback={loading()}>
              {(text) => (
                <For each={text().split("\n")}>
                  {(line) => (
                    <span
                      class={`block empty:min-h-2 ${line.startsWith("#") ? "text-control" : ""}`}
                      data-kind={line.startsWith("## ") ? "heading" : undefined}
                    >
                      {line}
                    </span>
                  )}
                </For>
              )}
            </Show>
          </pre>
        </Show>
      }
    >
      {(failed) => (
        <div class="min-h-85 flex-1">
          <Notice
            role="alert"
            details={failed().details}
            onRetry={() => void props.of.retry(failed().what)}
          >
            <p class="text-label">{t().exportDialog.failures[failed().what].title}</p>
            <p>{t().exportDialog.failures[failed().what].text}</p>
          </Notice>
        </div>
      )}
    </Show>
  );
}
