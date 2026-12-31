import type { AiSettingsDto } from "@followgrid/protocol-ts";
import type { JSX } from "@solidjs/web";
import { getVersion } from "@tauri-apps/api/app";
import { createSignal, onSettled, Show } from "solid-js";
import { Tabs, TabsList, TabsPanel, TabsTab } from "../components/Tabs";
import { Notice } from "../components/Notice";
import { COLUMN, PageHead } from "../components/PageHead";
import { errorMessage, getAiSettings } from "../ipc";
import { AiSettings } from "./AiSettings";
import { t } from "../i18n";
import { CaptureApp } from "./CaptureApp";
import { GeneralSettings } from "./GeneralSettings";
import { AudioPermissions } from "./AudioPermissions";
import { type PrivacyMode, privacyMode, sent } from "../rules/privacy";
import { providerLabel } from "../main/providers";
import { RetentionSettings } from "./RetentionSettings";
import { DataPath } from "./DataPath";
import { PAGE, Rows, Section } from "./SettingRow";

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
function About(props: { settings: AiSettingsDto | null; failure: string | null; onRetry: () => void }) {
  const [version, setVersion] = createSignal("");
  getVersion().then(setVersion, () => undefined);
  const Fact = (fact: { name: string; children: JSX.Element }) => (
    <div class="flex flex-wrap items-center justify-between gap-x-4 border-border-hairline px-5.5 py-4 not-first:border-t">
      <dt class="text-label">{fact.name}</dt>
      <dd class="m-0 wrap-anywhere select-text">{fact.children}</dd>
    </div>
  );
  return (
    <div class={PAGE}>
      <Show when={props.failure}>
        {(details) => (
          <Notice role="alert" details={details()} onRetry={props.onRetry}>
            {t().failures.privacy}
          </Notice>
        )}
      </Show>
      <Show when={props.settings}>
        {(settings) => (
          <Section id="about-privacy" title={MODE[privacyMode(settings())].title()}>
            <DataPath settings={settings()} />
            <p>{MODE[privacyMode(settings())].text(settings())}</p>
          </Section>
        )}
      </Show>
      <Section id="about-app" title="Followgrid" hint={t().about.tagline}>
        <Rows>
          <dl class="m-0">
            <Fact name={t().about.version}>
              <span class="font-geist-mono text-meta">{version()}</span>
            </Fact>
            <Fact name={t().about.licence}>Apache-2.0</Fact>
            <Fact name={t().about.source}>github.com/followgrid/followgrid</Fact>
          </dl>
        </Rows>
      </Section>
    </div>
  );
}

/** General preferences, permissions and audio test, audio capture and retention, AI (profile and models), and About, one tab each. */
export function Settings(props: { meetingLive: boolean; initialTab: SettingsTab }) {
  // Read again on every tab change, so About shows what was just chosen in the AI tab.
  const [ai, setAi] = createSignal<AiSettingsDto | null>(null);
  const [aiFailure, setAiFailure] = createSignal<string | null>(null);
  const loadMode = () => {
    getAiSettings().then(
      (settings) => {
        setAi(settings);
        setAiFailure(null);
      },
      (failure) => {
        setAi(null);
        setAiFailure(errorMessage(failure));
      },
    );
  };
  let page!: HTMLElement;
  onSettled(loadMode);
  const changeTab = () => {
    loadMode();
    // Another tab starts at its top, not where the last one was left.
    page.scrollIntoView();
  };
  return (
    <section class="page" ref={(element) => (page = element)} aria-labelledby="settings-title">
      <Tabs defaultValue={props.initialTab} onValueChange={changeTab}>
        <PageHead id="settings-title" title={t().settings.title}>
          <TabsList aria-label={t().settings.sections}>
            <TabsTab value="general">{t().settings.general}</TabsTab>
            <TabsTab value="permissions">{t().settings.permissions}</TabsTab>
            <TabsTab value="audio">{t().settings.audio}</TabsTab>
            <TabsTab value="ai">{t().settings.ai}</TabsTab>
            <TabsTab value="about">{t().settings.about}</TabsTab>
          </TabsList>
        </PageHead>
        <TabsPanel class={`${COLUMN} pt-5`} value="general">
          <GeneralSettings />
        </TabsPanel>
        <TabsPanel class={`${COLUMN} pt-5`} value="permissions">
          <AudioPermissions meetingLive={props.meetingLive} />
        </TabsPanel>
        <TabsPanel class={`${COLUMN} pt-5`} value="audio">
          <div class={PAGE}>
            <CaptureApp />
            <RetentionSettings />
          </div>
        </TabsPanel>
        <TabsPanel class={`${COLUMN} pt-5`} value="ai">
          <AiSettings />
        </TabsPanel>
        <TabsPanel class={`${COLUMN} pt-5`} value="about">
          <About settings={ai()} failure={aiFailure()} onRetry={loadMode} />
        </TabsPanel>
      </Tabs>
    </section>
  );
}
