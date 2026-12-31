import { Field, FieldDescription, FieldError, FieldLabel } from "@ui-sdk/solid/field";
import { createSignal } from "solid-js";
import { FIELD_ERROR, Input } from "../components/Field";
import { Icon } from "../components/Icon";
import { Select } from "../components/Select";
import { Section } from "./Section";

const LANGUAGES = [
  { value: "fr", label: "Français" },
  { value: "en", label: "English" },
  { value: "auto", label: "Détection automatique", first: true },
];

/** Text fields and lists. */
export function Fields() {
  const [language, setLanguage] = createSignal("fr");

  return (
    <Section id="champs" title="Champs de saisie" note="Bord visible ; au focus il devient un trait d'encre de 2 px ; invalide : bord épaissi et message, en noir.">
      <div class="grid grid-cols-[repeat(auto-fit,minmax(16rem,1fr))] gap-6">
        <Field>
          <FieldLabel class="text-label">Titre de la réunion</FieldLabel>
          <Input placeholder="Point produit" />
          <FieldDescription class="text-meta text-text-secondary">Visible dans la liste des réunions.</FieldDescription>
        </Field>
        <Field invalid>
          <FieldLabel class="text-label">Clé d'API</FieldLabel>
          <Input defaultValue="sk-" />
          <FieldError class={FIELD_ERROR}>
            <Icon name="circle-alert" size={14} />
            Cette clé est trop courte.
          </FieldError>
        </Field>
        <Field>
          <FieldLabel class="text-label">Désactivé</FieldLabel>
          <Input disabled placeholder="Démarrez une capture pour prendre des notes" />
        </Field>
        <Field>
          <FieldLabel class="text-label">Langue de transcription</FieldLabel>
          <Select value={language()} items={LANGUAGES} onChange={setLanguage} />
        </Field>
        <Field>
          <FieldLabel class="text-label">Liste désactivée</FieldLabel>
          <Select value="fr" items={LANGUAGES} disabled onChange={setLanguage} />
        </Field>
      </div>
    </Section>
  );
}
