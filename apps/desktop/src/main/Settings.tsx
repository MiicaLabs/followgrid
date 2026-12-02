import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/solid/tabs";
import { AiSettings } from "./AiSettings";
import { t } from "../i18n";
import { CaptureApp } from "./CaptureApp";
import { LanguageSettings } from "./LanguageSettings";
import { PermissionOnboarding } from "./PermissionOnboarding";
import { RetentionSettings } from "./RetentionSettings";

/** Language, permissions and audio test, audio capture and retention, and the AI profile, one tab each. */
export function Settings(props: { meetingLive: boolean }) {
  return (
    <section class="settings" aria-labelledby="settings-title">
      <h1 id="settings-title">{t().settings.title}</h1>
      <Tabs defaultValue="general">
        <TabsList aria-label={t().settings.sections}>
          <TabsTab value="general">{t().settings.general}</TabsTab>
          <TabsTab value="permissions">{t().settings.permissions}</TabsTab>
          <TabsTab value="audio">{t().settings.audio}</TabsTab>
          <TabsTab value="ai">{t().settings.ai}</TabsTab>
        </TabsList>
        <TabsPanel value="general">
          <LanguageSettings />
        </TabsPanel>
        <TabsPanel value="permissions">
          <PermissionOnboarding meetingLive={props.meetingLive} />
        </TabsPanel>
        <TabsPanel value="audio">
          <div class="column">
            <CaptureApp />
            <RetentionSettings />
          </div>
        </TabsPanel>
        <TabsPanel value="ai">
          <AiSettings />
        </TabsPanel>
      </Tabs>
    </section>
  );
}
