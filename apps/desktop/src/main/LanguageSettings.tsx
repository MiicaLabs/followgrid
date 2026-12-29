import { languageChoice, setLanguageChoice, t, type LanguageChoice } from "../i18n";
import { RowSelect, Section, SettingRow } from "./SettingRow";

/** The UI language: the system's, or English or French whatever the system says. */
export function LanguageSettings() {
  // Language names are written in their own language so each is found whatever the UI shows.
  const items = () => [
    { value: "system", label: t().language.system },
    { value: "en", label: "English" },
    { value: "fr", label: "Français" },
  ];

  return (
    <Section id="language">
      <SettingRow id="language-title" label={t().language.title} help={t().language.hint}>
        <RowSelect
          value={languageChoice()}
          items={items()}
          labelledBy="language-title"
          describedBy="language-title-help"
          onChange={(value) => setLanguageChoice(value as LanguageChoice)}
        />
      </SettingRow>
    </Section>
  );
}
