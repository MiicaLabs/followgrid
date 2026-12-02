import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/solid/tabs";
import { AiSettings } from "./AiSettings";
import { CaptureApp } from "./CaptureApp";
import { PermissionOnboarding } from "./PermissionOnboarding";
import { RetentionSettings } from "./RetentionSettings";

/** Permissions and audio test, audio retention and the AI profile, one tab each. */
export function Settings(props: { meetingLive: boolean }) {
  return (
    <section class="settings" aria-labelledby="settings-title">
      <h1 id="settings-title">Settings</h1>
      <Tabs defaultValue="permissions">
        <TabsList aria-label="Settings sections">
          <TabsTab value="permissions">Permissions</TabsTab>
          <TabsTab value="audio">Audio</TabsTab>
          <TabsTab value="ai">AI</TabsTab>
        </TabsList>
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
