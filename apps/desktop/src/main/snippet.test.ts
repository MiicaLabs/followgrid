import { describe, expect, it } from "vitest";
import { snippetPieces } from "./snippet";

/** The pieces as one string, matches between asterisks. */
const shown = (snippet: string, query: string) =>
  snippetPieces(snippet, query)
    .map((piece) => (piece.match ? `*${piece.text}*` : piece.text))
    .join("");

describe("snippetPieces", () => {
  it("marks the daemon's matches, whatever their case and accents", () => {
    expect(shown("[Réunion] [Budget] Q3", "reunion BUDGET")).toBe("*Réunion* *Budget* Q3");
    expect(shown("la [feuille de route] T1", "feuille-de-route")).toContain("*feuille de route*");
  });

  it("keeps the brackets someone wrote", () => {
    const note = "- [ ] envoyer la [[liste]] [TODO] (voir [le dossier](url))";
    expect(shown(note, "liste")).toBe("- [ ] envoyer la [*liste*] [TODO] (voir [le dossier](url))");
    // A lone bracket in the text, next to a match.
    expect(shown("[[budget] sync", "budget")).toBe("[*budget* sync");
    expect(shown("[budget]] sync", "budget")).toBe("*budget*] sync");
  });

  it("leaves a passage found by meaning, searched with no words, as it is", () => {
    expect(snippetPieces("un passage [inaudible]", "")).toEqual([{ text: "un passage [inaudible]", match: false }]);
  });

  it("shortens what comes before the first match so that the match shows", () => {
    const text = shown("…le quatorze, ça nous laisse encore une bonne semaine de [recette].", "recette");
    expect(text).toBe("…encore une bonne semaine de *recette*.");
  });

  it("never takes markup for anything but text", () => {
    expect(snippetPieces("<img src=x> [a]", "a")).toEqual([
      { text: "<img src=x> ", match: false },
      { text: "a", match: true },
    ]);
  });
});
