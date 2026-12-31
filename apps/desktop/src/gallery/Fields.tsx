import { Field, FieldDescription, FieldError, FieldLabel } from "@ui-sdk/solid/field";
import { Input } from "@ui-sdk/solid/input";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { Textarea } from "@ui-sdk/solid/textarea";
import { For } from "solid-js";
import { Icon } from "../components/Icon";
import { Section } from "./Section";

/** Text fields and lists. */
export function Fields() {
  return (
    <Section id="champs" title="Champs de saisie" note="Bord visible ; au focus il devient un trait d'encre de 2 px ; invalide : bord épaissi et message, en noir.">
      <div class="g-grid">
        <Field>
          <FieldLabel>Titre de la réunion</FieldLabel>
          <Input placeholder="Point produit" />
          <FieldDescription>Visible dans la liste des réunions.</FieldDescription>
        </Field>
        <Field invalid>
          <FieldLabel>Clé d'API</FieldLabel>
          <Input defaultValue="sk-" />
          <FieldError>
            <Icon name="circle-alert" size={14} />
            Cette clé est trop courte.
          </FieldError>
        </Field>
        <Field>
          <FieldLabel>Focus</FieldLabel>
          <Input data-g-state="Focus" defaultValue="Point produit" />
        </Field>
        <Field>
          <FieldLabel>Désactivé</FieldLabel>
          <Input disabled placeholder="Démarrez une capture pour prendre des notes" />
        </Field>
        <Field>
          <FieldLabel>Notes</FieldLabel>
          <Textarea placeholder="Décisions, actions, questions…" />
        </Field>
        <Field>
          <FieldLabel>Langue de transcription</FieldLabel>
          <Select
            defaultValue="fr"
            items={[
              { value: "fr", label: "Français" },
              { value: "en", label: "English" },
              { value: "auto", label: "Détection automatique" },
            ]}
          >
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <For each={[["fr", "Français"], ["en", "English"], ["auto", "Détection automatique"]]}>
                {([value, label]) => <SelectItem value={value!}>{label}</SelectItem>}
              </For>
            </SelectContent>
          </Select>
        </Field>
        <Field>
          <FieldLabel>Liste désactivée</FieldLabel>
          <Select defaultValue="fr" disabled items={[{ value: "fr", label: "Français" }]}>
            <SelectTrigger>
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              <SelectItem value="fr">Français</SelectItem>
            </SelectContent>
          </Select>
        </Field>
      </div>
    </Section>
  );
}
