import { For, Show } from "solid-js";
import { Button } from "../components/Button";
import { Icon } from "../components/Icon";
import { t } from "../i18n";
import type { Export } from "./createExport";

const loading = () => <span class="export-loading">{t().exportDialog.loading}</span>;

/** What the file will hold: the source for Markdown, a page for PDF and DOCX. A failure takes its place. */
export function ExportPreview(props: { of: Export }) {
  return (
    <Show
      when={props.of.failure()}
      fallback={
        <div class="export-sheet" data-paged={props.of.format() === "md" ? undefined : ""}>
          <Show
            when={props.of.format() === "md"}
            fallback={
              <div
                class="export-preview"
                role="group"
                tabindex="0"
                aria-label={t().exportDialog.preview}
                ref={(element) => props.of.setView(element)}
              >
                <Show when={props.of.page()} fallback={loading()}>
                  {(lines) => <For each={lines()}>{(line) => <p data-kind={line.kind}>{line.text}</p>}</For>}
                </Show>
              </div>
            }
          >
            <pre
              class="export-preview"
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
                        class={line.startsWith("#") ? "export-heading" : undefined}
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
        </div>
      }
    >
      {(failed) => (
        <div class="export-sheet">
          <div class="export-failure" role="alert">
            <Icon name="octagon-alert" size={18} />
            <div>
              <p class="export-failure-title">{t().exportDialog.failures[failed().what].title}</p>
              <p>{t().exportDialog.failures[failed().what].text}</p>
              <Button size="sm" disabled={props.of.busy()} onClick={() => void props.of.retry(failed().what)}>
                {t().popover.retry}
              </Button>
              <details>
                <summary>{t().problems.details}</summary>
                <code>{failed().details}</code>
              </details>
            </div>
          </div>
        </div>
      )}
    </Show>
  );
}
