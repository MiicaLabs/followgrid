import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@ui-sdk/solid/menu";
import { Switch, SwitchThumb } from "@ui-sdk/solid/switch";
import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/solid/tabs";
import { For } from "solid-js";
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
                <label data-slot="label">
                  <Switch defaultChecked={on} disabled={disabled}>
                    <SwitchThumb />
                  </Switch>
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
          <MenuTrigger>Réunion</MenuTrigger>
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
