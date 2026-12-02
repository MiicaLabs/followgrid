import { describe, expect, it } from "vitest";
import { NOTE_KINDS, parseNoteKind } from "../src/note-kind";

describe("parseNoteKind", () => {
  it("takes a leading kind off the text", () => {
    expect(parseNoteKind("/decision ship Friday")).toEqual({ kind: "decision", text: "ship Friday" });
    expect(parseNoteKind("/action  send the deck ")).toEqual({ kind: "action", text: "send the deck" });
    expect(parseNoteKind("/question budget?")).toEqual({ kind: "question", text: "budget?" });
  });

  it("accepts every kind, any case, and leading spaces", () => {
    for (const kind of NOTE_KINDS) {
      expect(parseNoteKind(`  /${kind.toUpperCase()} x`)).toEqual({ kind, text: "x" });
    }
  });

  it("returns an empty text for a kind alone", () => {
    expect(parseNoteKind("/decision")).toEqual({ kind: "decision", text: "" });
    expect(parseNoteKind("/question   ")).toEqual({ kind: "question", text: "" });
  });

  it("leaves other text alone", () => {
    for (const text of ["plain note", "", "/decisions ship", "/important x", "a /decision b", "//decision x"]) {
      expect(parseNoteKind(text)).toEqual({ kind: null, text });
    }
  });
});
