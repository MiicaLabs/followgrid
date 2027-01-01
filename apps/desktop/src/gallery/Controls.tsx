import { For } from "solid-js";
import { buttonClass } from "../components/Button";
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "../components/Menu";
import { Switch } from "../components/Switch";
import { Tabs, TabsList, TabsPanel, TabsTab } from "../components/Tabs";
import { Section, Specimen } from "./Section";

/** Switches, tabs and menus. */
export function Controls(props: { onChoice: (choice: string) => void }) {
  return (
    <Section id="controles" title="Contrôles">
      <Specimen label="Interrupteur · repos et désactivé">
        <For each={[false, true]}>
          {(disabled) => (
            <For each={[true, false]}>
              {(on) => (
                <label data-slot="label" class="items-center">
                  <Switch defaultChecked={on} disabled={disabled} />
                  {on ? "Activé" : "Coupé"}
                </label>
              )}
            </For>
          )}
        </For>
      </Specimen>
      <Specimen label="Onglets">
        <Tabs defaultValue="notes">
          <TabsList aria-label="Réunion">
            <TabsTab value="notes">Notes</TabsTab>
            <TabsTab value="transcript">Transcription</TabsTab>
          </TabsList>
          <TabsPanel value="notes">Compte rendu et notes, reliés à l'audio.</TabsPanel>
          <TabsPanel value="transcript">Une prise de parole par bloc.</TabsPanel>
        </Tabs>
      </Specimen>
      <Specimen label="Menu">
        <Menu onAction={(value) => props.onChoice(String(value))}>
          <MenuTrigger class={buttonClass()}>Réunion</MenuTrigger>
          <MenuContent>
            <MenuItem value="rename">Renommer</MenuItem>
            <MenuItem value="export" shortcut="mod+e">
              Exporter en Markdown
            </MenuItem>
            <MenuSeparator />
            <MenuItem value="delete">Supprimer…</MenuItem>
          </MenuContent>
        </Menu>
      </Specimen>
    </Section>
  );
}
