import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/solid/tabs";
import { getVersion } from "@tauri-apps/api/app";
import { createSignal, onSettled, Show } from "solid-js";
import { Icon } from "../components/Icon";
import { getAiSettings } from "../ipc";
import type { PrivacyMode } from "../components/Sidebar";
import { AiSettings } from "./AiSettings";
import { t } from "../i18n";
import { CaptureApp } from "./CaptureApp";
import { LanguageSettings } from "./LanguageSettings";
import { PermissionOnboarding } from "./PermissionOnboarding";
import { privacyMode } from "./privacy";
import { RetentionSettings } from "./RetentionSettings";
import { Section, SettingRow } from "./SettingRow";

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
  const Fact = (fact: { name: string; value: string }) => (
    <div class="set-row">
      <dt class="set-text">{fact.name}</dt>
      <dd class="set-control">{fact.value}</dd>
    </div>
  );
  return (
    <div class="set-page">
      <Show when={props.mode}>
        {(mode) => (
          <Section id="about-privacy" title={t().about.privacy}>
            <div class="set-row set-privacy">
              {/* No reassuring mark once something leaves the computer. */}
              <Icon name={mode() === "local" ? "lock" : "triangle-alert"} size={16} />
              <div class="set-text">
                <p class="set-label">{MODE[mode()].title()}</p>
                <p class="set-help">{MODE[mode()].text()}</p>
              </div>
            </div>
          </Section>
        )}
      </Show>
      <Section id="about-app" title="Followgrid" hint={t().about.tagline}>
        <dl>
          <Fact name={t().about.version} value={version()} />
          <Fact name={t().about.licence} value="Apache-2.0" />
          <Fact name={t().about.source} value="github.com/followgrid/followgrid" />
        </dl>
      </Section>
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
  // The header takes a hairline once the page has scrolled under it: this mark has then left the view.
  let top!: HTMLDivElement;
  const [scrolled, setScrolled] = createSignal(false);
  onSettled(() => {
    loadMode();
    const observer = new IntersectionObserver(([entry]) => setScrolled(!entry!.isIntersecting));
    observer.observe(top);
    return () => observer.disconnect();
  });
  const changeTab = () => {
    loadMode();
    // Another tab starts at its top, not where the last one was left.
    top.scrollIntoView({ block: "nearest" });
  };
  return (
    <section class="settings" aria-labelledby="settings-title">
      <div class="settings-top" ref={(element) => (top = element)} />
      <Tabs defaultValue={props.initialTab} onValueChange={changeTab}>
        {/* The header covers the window's drag strip, so it drags the window itself. */}
        <div class="settings-head" data-scrolled={scrolled() ? "" : undefined} data-tauri-drag-region>
          <div class="settings-column" data-tauri-drag-region>
            <h1 id="settings-title" data-tauri-drag-region>
              {t().settings.title}
            </h1>
            <TabsList aria-label={t().settings.sections}>
              <TabsTab value="general">{t().settings.general}</TabsTab>
              <TabsTab value="permissions">{t().settings.permissions}</TabsTab>
              <TabsTab value="audio">{t().settings.audio}</TabsTab>
              <TabsTab value="ai">{t().settings.ai}</TabsTab>
              <TabsTab value="about">{t().settings.about}</TabsTab>
            </TabsList>
          </div>
        </div>
        <TabsPanel class="settings-column" value="general">
          <LanguageSettings />
        </TabsPanel>
        <TabsPanel class="settings-column" value="permissions">
          <PermissionOnboarding meetingLive={props.meetingLive} />
        </TabsPanel>
        <TabsPanel class="settings-column" value="audio">
          <div class="set-page">
            <CaptureApp />
            <RetentionSettings />
          </div>
        </TabsPanel>
        <TabsPanel class="settings-column" value="ai">
          <AiSettings />
        </TabsPanel>
        <TabsPanel class="settings-column" value="about">
          <About mode={mode()} />
        </TabsPanel>
      </Tabs>
    </section>
  );
}
