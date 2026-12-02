import { createSignal } from "solid-js";
import { en, type Messages } from "./locales/en";
import { fr } from "./locales/fr";

export type Language = "en" | "fr";
export type LanguageChoice = Language | "system";

const STORAGE_KEY = "followgrid.language";
const DICTIONARIES: Record<Language, Messages> = { en, fr };

function storedChoice(): LanguageChoice {
  try {
    const value = localStorage.getItem(STORAGE_KEY);
    return value === "en" || value === "fr" ? value : "system";
  } catch {
    return "system";
  }
}

const systemLanguage = (): Language => (navigator.language.toLowerCase().startsWith("fr") ? "fr" : "en");

const [choice, setChoice] = createSignal<LanguageChoice>(storedChoice());

/** The language the UI shows: the stored choice, or the system language. */
export const language = (): Language => {
  const current = choice();
  return current === "system" ? systemLanguage() : current;
};

/** The active dictionary; read it inside JSX so a language change updates the text. */
export const t = (): Messages => DICTIONARIES[language()];

export const languageChoice = choice;

export function setLanguageChoice(value: LanguageChoice) {
  try {
    if (value === "system") localStorage.removeItem(STORAGE_KEY);
    else localStorage.setItem(STORAGE_KEY, value);
  } catch {
    // Storage unavailable: the choice still applies to this window until it closes.
  }
  setChoice(value);
  document.documentElement.lang = language();
}

document.documentElement.lang = language();

// The popover and the main window share storage: a choice made in one applies to the other.
window.addEventListener("storage", (event) => {
  if (event.key !== STORAGE_KEY) return;
  setChoice(storedChoice());
  document.documentElement.lang = language();
});
