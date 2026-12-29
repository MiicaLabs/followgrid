import { Tabs, TabsList, TabsPanel, TabsTab } from "@ui-sdk/solid/tabs";
import type { AiSettingsDto } from "@followgrid/protocol-ts";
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
import { privacyMode, sent } from "./privacy";
import { providerLabel } from "./providers";
import { RetentionSettings } from "./RetentionSettings";
import { Section, SettingRow } from "./SettingRow";

export type SettingsTab = "general" | "permissions" | "audio" | "ai" | "about";

const MODE: Record<PrivacyMode, { title: () => string; text: (settings: AiSettingsDto) => string }> = {
  local: { title: () => t().about.modeLocal, text: () => t().about.textLocal },
  "cloud-summary": {
    title: () => t().about.modeCloudSummary,
    text: (settings) => t().about.textCloudSummary(providerLabel(settings.base_url) ?? t().repair.theProvider),
  },
  "cloud-speech": {
    title: () => t().about.modeCloudSpeech,
    text: (settings) =>
      t().about.textCloudSpeech(
        providerLabel(settings.stt_base_url) ?? t().repair.theProvider,
        sent(settings).text ? providerLabel(settings.base_url) : null,
      ),
  },
};

/** Where the data goes, then the version, licence and project. */
function About(props: { settings: AiSettingsDto | null }) {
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
      <Show when={props.settings}>
        {(settings) => (
          <Section id="about-privacy" title={t().about.privacy}>
            <div class="set-row set-privacy">
              {/* No reassuring mark once something leaves the computer. */}
              <Icon name={privacyMode(settings()) === "local" ? "lock" : "triangle-alert"} size={16} />
              <div class="set-text">
                <p class="set-label">{MODE[privacyMode(settings())].title()}</p>
                <p class="set-help">{MODE[privacyMode(settings())].text(settings())}</p>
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
  const [ai, setAi] = createSignal<AiSettingsDto | null>(null);
  const loadMode = () => {
    getAiSettings().then(setAi, () => setAi(null));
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
          <About settings={ai()} />
        </TabsPanel>
      </Tabs>
    </section>
  );
}
