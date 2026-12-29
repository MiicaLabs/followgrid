import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/solid/tabs";
import { getVersion } from "@tauri-apps/api/app";
import { createSignal, onSettled, Show } from "solid-js";
import { getAiSettings } from "../ipc";
import type { PrivacyMode } from "../components/Sidebar";
import { Icon } from "../components/Icon";
import { AiSettings } from "./AiSettings";
import { t } from "../i18n";
import { CaptureApp } from "./CaptureApp";
import { LanguageSettings } from "./LanguageSettings";
import { PermissionOnboarding } from "./PermissionOnboarding";
import { privacyMode } from "./privacy";
import { RetentionSettings } from "./RetentionSettings";

export type SettingsTab = "general" | "permissions" | "audio" | "ai" | "about";

const MODE: Record<PrivacyMode, { title: () => string; text: () => string }> = {
  local: { title: () => t().about.modeLocal, text: () => t().about.textLocal },
  "cloud-summary": { title: () => t().about.modeCloudSummary, text: () => t().about.textCloudSummary },
  "cloud-speech": { title: () => t().about.modeCloudSpeech, text: () => t().about.textCloudSpeech },
};

/** Where the data goes, then the version, licence and project. */
function About(props: { mode: PrivacyMode | null }) {
  const [version, setVersion] = createSignal("");
  getVersion().then(setVersion, () => undefined);
  return (
    <div class="column">
      <section class="settings-step" aria-labelledby="about-privacy">
        <h2 id="about-privacy">{t().about.privacy}</h2>
        <Show when={props.mode}>
          {(mode) => (
            <>
              <p class="privacy-mode">
                <Icon name="shield-check" size={14} />
                {MODE[mode()].title()}
              </p>
              <p class="hint">{MODE[mode()].text()}</p>
            </>
          )}
        </Show>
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
export function Settings(props: { meetingLive: boolean; initialTab: SettingsTab }) {
  // Read again on every tab change, so About shows what was just chosen in the AI tab. Unknown shows nothing.
  const [mode, setMode] = createSignal<PrivacyMode | null>(null);
  const loadMode = () => {
    getAiSettings().then(
      (settings) => setMode(privacyMode(settings)),
      () => setMode(null),
    );
  };
  onSettled(loadMode);
  return (
    <section class="settings" aria-labelledby="settings-title">
      <h1 id="settings-title">{t().settings.title}</h1>
      <Tabs defaultValue={props.initialTab} onValueChange={loadMode}>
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
          <About mode={mode()} />
        </TabsPanel>
      </Tabs>
    </section>
  );
}
