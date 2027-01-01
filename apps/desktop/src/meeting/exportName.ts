import type { ExportFormatDto } from "@followgrid/protocol-ts";

/** The characters a file name cannot hold on some system, besides control characters. */
const FORBIDDEN = /[\\/:*?"<>|]/g;

/**
 * The name the export is saved under: `YYYY-MM-DD <title>.<extension>`, as the shell builds it. The shell
 * decides the real name (it adds a number when the name is taken); this one is for display.
 */
export function exportFileName(title: string, startedAtMs: number, extension = "md"): string {
  const spaced = Array.from(title, (c) => (c < " " || c === "\x7f" || FORBIDDEN.test(c) ? " " : c)).join("");
  FORBIDDEN.lastIndex = 0;
  const words = spaced.split(/\s+/).filter(Boolean).join(" ");
  const cut = Array.from(words.replace(/^[. ]+|[. ]+$/g, "")).slice(0, 80).join("");
  const name = cut.replace(/[. ]+$/, "") || "Meeting";
  return `${new Date(startedAtMs).toISOString().slice(0, 10)} ${name}.${extension}`;
}

/** The format kept from last time; PDF when nothing usable was kept. */
export const storedFormat = (value: string | null): ExportFormatDto => (value === "docx" || value === "md" ? value : "pdf");

/** Whole kilobytes (1 000 bytes), at least 1 for any content. */
export const kilobytes = (bytes: number): number => Math.max(1, Math.round(bytes / 1000));

/** "about 2 900": rounded to ten under a thousand, to a hundred above. */
export const approximateWords = (count: number): number =>
  count < 100 ? count : count < 1000 ? Math.round(count / 10) * 10 : Math.round(count / 100) * 100;
