import { Field, FieldLabel } from "@ui-sdk/solid/field";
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
    <section class="language-settings" aria-labelledby="language-title">
      <h2 id="language-title">{t().language.title}</h2>
      <Field>
        <FieldLabel>{t().language.label}</FieldLabel>
        <Select
          value={languageChoice()}
          items={items()}
          aria-describedby="language-help"
          onValueChange={(value) => {
            if (value !== null) setLanguageChoice(value as LanguageChoice);
          }}
        >
          <SelectTrigger>
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <For each={items()}>{(item) => <SelectItem value={item.value}>{item.label}</SelectItem>}</For>
          </SelectContent>
        </Select>
      </Field>
      <p id="language-help" class="hint">
        {t().language.hint}
      </p>
    </section>
  );
}
