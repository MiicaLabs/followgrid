import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { For } from "solid-js";
import { languageChoice, setLanguageChoice, t, type LanguageChoice } from "../i18n";

/** The UI language: the system's, or English or French whatever the system says. */
export function LanguageSettings() {
  // Language names are written in their own language so each is found whatever the UI shows.
  const items = () => [
    { value: "system", label: t().language.system },
    { value: "en", label: "English" },
    { value: "fr", label: "Français" },
  ];

  return (
    <section class="settings-step" aria-labelledby="language-title">
      <h2 id="language-title">{t().language.title}</h2>
      <p id="language-help" class="hint">
        {t().language.hint}
      </p>
      <Select
        value={languageChoice()}
        items={items()}
        onValueChange={(value) => {
          if (value !== null) setLanguageChoice(value as LanguageChoice);
        }}
      >
        <SelectTrigger aria-labelledby="language-title" aria-describedby="language-help">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          <For each={items()}>{(item) => <SelectItem value={item.value}>{item.label}</SelectItem>}</For>
        </SelectContent>
      </Select>
    </section>
  );
}
