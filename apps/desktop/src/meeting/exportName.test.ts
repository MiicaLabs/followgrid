import { describe, expect, it } from "vitest";
import { approximateWords, exportFileName, kilobytes, storedFormat } from "./exportName";

const NOV_14_2023 = 1_700_000_000_000;

describe("exportFileName", () => {
  it("is the UTC date and the title", () => {
    expect(exportFileName("Weekly sync", NOV_14_2023)).toBe("2023-11-14 Weekly sync.md");
  });

  it("takes the extension of the format", () => {
    expect(exportFileName("Weekly sync", NOV_14_2023, "pdf")).toBe("2023-11-14 Weekly sync.pdf");
    expect(exportFileName("Weekly sync", NOV_14_2023, "docx")).toBe("2023-11-14 Weekly sync.docx");
  });

  it("keeps a title from naming another path or a hidden file", () => {
    expect(exportFileName('a/b\\c:d*e?f"g<h>i|j', NOV_14_2023)).toBe("2023-11-14 a b c d e f g h i j.md");
    expect(exportFileName("../../etc/passwd", NOV_14_2023)).toBe("2023-11-14 etc passwd.md");
    expect(exportFileName(".hidden", NOV_14_2023)).toBe("2023-11-14 hidden.md");
    expect(exportFileName("one\ntwo\0three\t four", NOV_14_2023)).toBe("2023-11-14 one two three four.md");
  });

  it("falls back for an empty title and cuts a long one on a character", () => {
    for (const empty of ["", "   ", "...", " . ", "/", "\n"]) {
      expect(exportFileName(empty, NOV_14_2023)).toBe("2023-11-14 Meeting.md");
    }
    expect(exportFileName("é".repeat(200), NOV_14_2023)).toBe(`2023-11-14 ${"é".repeat(80)}.md`);
    expect(exportFileName(`${"a".repeat(79)} tail`, NOV_14_2023)).toBe(`2023-11-14 ${"a".repeat(79)}.md`);
  });
});

describe("sizes", () => {
  it("shows at least one kilobyte and rounds the rest", () => {
    expect(kilobytes(10)).toBe(1);
    expect(kilobytes(2_600)).toBe(3);
  });

  it("rounds the word count so it reads as an estimate", () => {
    expect(approximateWords(42)).toBe(42);
    expect(approximateWords(437)).toBe(440);
    expect(approximateWords(2_873)).toBe(2_900);
  });
});

describe("storedFormat", () => {
  it("is PDF until another format was chosen", () => {
    expect([null, "", "html", "pdf"].map(storedFormat)).toEqual(["pdf", "pdf", "pdf", "pdf"]);
    expect(["docx", "md"].map(storedFormat)).toEqual(["docx", "md"]);
  });
});
