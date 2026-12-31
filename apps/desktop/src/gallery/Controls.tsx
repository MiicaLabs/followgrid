import { Checkbox, CheckboxIndicator } from "@ui-sdk/solid/checkbox";
import { Menu, MenuContent, MenuItem, MenuSeparator, MenuTrigger } from "@ui-sdk/solid/menu";
import { Radio, RadioGroup, RadioIndicator } from "@ui-sdk/solid/radio";
import { SegmentedControl, SegmentedControlIndicator, SegmentedControlItem } from "@ui-sdk/solid/segmented-control";
import { Switch, SwitchThumb } from "@ui-sdk/solid/switch";
import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/solid/tabs";
import { Tooltip, TooltipContent, TooltipTrigger } from "@ui-sdk/solid/tooltip";
import { Section, Specimen } from "./Section";

/** Switches, tabs and menus. */
export function Controls(props: { onChoice: (choice: string) => void }) {
  return (
    <Section id="controles" title="Contrôles">
      <div class="g-grid">
        <Specimen label="Interrupteur">
          <label data-slot="label">
            <Switch defaultChecked>
              <SwitchThumb />
            </Switch>
            Mode Local Strict
          </label>
          <label data-slot="label">
            <Switch>
              <SwitchThumb />
            </Switch>
            Mode Zéro Audio
          </label>
        </Specimen>
        <Specimen label="Case à cocher">
          <label data-slot="label">
            <Checkbox defaultChecked>
              <CheckboxIndicator />
            </Checkbox>
            Conserver l'audio
          </label>
          <label data-slot="label">
            <Checkbox>
              <CheckboxIndicator />
            </Checkbox>
            Notifier à la fin
          </label>
        </Specimen>
        <Specimen label="Radio">
          <RadioGroup defaultValue="keep" aria-label="Rétention de l'audio">
            <label data-slot="label">
              <Radio value="keep">
                <RadioIndicator />
              </Radio>
              Conserver
            </label>
            <label data-slot="label">
              <Radio value="zero">
                <RadioIndicator />
              </Radio>
              Supprimer après transcription
            </label>
          </RadioGroup>
        </Specimen>
        <Specimen label="Contrôle segmenté">
          <SegmentedControl defaultValue="notes" aria-label="Vue">
            <SegmentedControlIndicator />
            <SegmentedControlItem value="notes">Notes</SegmentedControlItem>
            <SegmentedControlItem value="transcript">Transcript</SegmentedControlItem>
            <SegmentedControlItem value="actions">Actions</SegmentedControlItem>
          </SegmentedControl>
        </Specimen>
      </div>
      <Specimen label="Onglets">
        <Tabs defaultValue="notes">
          <TabsList aria-label="Réunion">
            <TabsTab value="notes">Notes</TabsTab>
            <TabsTab value="transcript">Transcript</TabsTab>
            <TabsTab value="actions">Actions</TabsTab>
          </TabsList>
          <TabsPanel value="notes">Notes humaines et synthèse, reliées à l'audio.</TabsPanel>
          <TabsPanel value="transcript">Le transcript n'apparaît jamais dans le popover.</TabsPanel>
          <TabsPanel value="actions">Les actions proposées attendent votre validation.</TabsPanel>
        </Tabs>
      </Specimen>
      <Specimen label="Menu, info-bulle, raccourci">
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
        <Tooltip>
          <TooltipTrigger aria-label="Aide sur le mode Local Strict">?</TooltipTrigger>
          <TooltipContent>Aucun appel réseau sortant.</TooltipContent>
        </Tooltip>
        <span>
          <kbd class="kbd">⌘</kbd> <kbd class="kbd">W</kbd>
        </span>
      </Specimen>
      <Specimen label="Désactivé · interrupteur et radio">
        <label data-slot="label">
          <Switch disabled defaultChecked>
            <SwitchThumb />
          </Switch>
          Activé
        </label>
        <label data-slot="label">
          <Switch disabled>
            <SwitchThumb />
          </Switch>
          Coupé
        </label>
        <RadioGroup aria-label="Choix désactivé">
          <label data-slot="label">
            <Radio value="off" disabled>
              <RadioIndicator />
            </Radio>
            Indisponible
          </label>
        </RadioGroup>
      </Specimen>
    </Section>
  );
}
