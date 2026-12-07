import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/solid/tabs";
import { getVersion } from "@tauri-apps/api/app";
import { createSignal } from "solid-js";
import type { PrivacyMode } from "../components/Sidebar";
import { Icon } from "../components/Icon";
import { AiSettings } from "./AiSettings";
import { t } from "../i18n";
import { CaptureApp } from "./CaptureApp";
import { LanguageSettings } from "./LanguageSettings";
import { PermissionOnboarding } from "./PermissionOnboarding";
import { RetentionSettings } from "./RetentionSettings";

export type SettingsTab = "general" | "permissions" | "audio" | "ai" | "about";

const MODE_TEXT = {
  local: () => t().about.modeLocal,
  "cloud-summary": () => t().about.modeCloudSummary,
  "cloud-speech": () => t().about.modeCloudSpeech,
} as const;

/** Where the data goes, then the version, licence and project. */
function About(props: { mode: PrivacyMode }) {
  const [version, setVersion] = createSignal("");
  getVersion().then(setVersion, () => undefined);
  return (
    <div class="column">
      <section class="settings-step" aria-labelledby="about-privacy">
        <h2 id="about-privacy">{t().about.privacy}</h2>
        <p class="privacy-mode">
          <Icon name="shield-check" size={14} />
          {MODE_TEXT[props.mode]()}
        </p>
        <p class="hint">{t().about.privacyText}</p>
      </section>
      <section class="settings-step" aria-labelledby="about-app">
        <h2 id="about-app">Followgrid</h2>
        <p class="hint">{t().about.tagline}</p>
        <dl class="about-facts">
          <dt>{t().about.version}</dt>
          <dd>{version()}</dd>
          <dt>{t().about.licence}</dt>
          <dd>Apache-2.0</dd>
          <dt>{t().about.source}</dt>
          <dd>github.com/followgrid/followgrid</dd>
        </dl>
      </section>
    </div>
  );
}

/** Language, permissions and audio test, audio capture and retention, AI (profile and models), and About, one tab each. */
export function Settings(props: { meetingLive: boolean; initialTab: SettingsTab; mode: PrivacyMode }) {
  return (
    <section class="settings" aria-labelledby="settings-title">
      <h1 id="settings-title">{t().settings.title}</h1>
      <Tabs defaultValue={props.initialTab}>
        <TabsList aria-label={t().settings.sections}>
          <TabsTab value="general">{t().settings.general}</TabsTab>
          <TabsTab value="permissions">{t().settings.permissions}</TabsTab>
          <TabsTab value="audio">{t().settings.audio}</TabsTab>
          <TabsTab value="ai">{t().settings.ai}</TabsTab>
          <TabsTab value="about">{t().settings.about}</TabsTab>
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
        <TabsPanel value="about">
          <About mode={props.mode} />
        </TabsPanel>
      </Tabs>
    </section>
  );
}
