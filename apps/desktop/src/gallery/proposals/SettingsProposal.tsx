import { Button } from "@ui-sdk/solid/button";
import { Field, FieldError, FieldLabel } from "@ui-sdk/solid/field";
import { Input } from "@ui-sdk/solid/input";
import { Radio, RadioGroup, RadioIndicator } from "@ui-sdk/solid/radio";
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from "@ui-sdk/solid/select";
import { Switch, SwitchThumb } from "@ui-sdk/solid/switch";
import { Tabs, TabsList, TabsTab } from "@ui-sdk/solid/tabs";
import type { JSX } from "@solidjs/web";
import { createSignal, For, Show } from "solid-js";
import { Icon, type IconName } from "../Icon";
import { Notice } from "../../components/Notice";
import type { PrivacyMode } from "../../components/Sidebar";
import { fr } from "../../locales/fr";
import type { ProposalSpec } from ".";
import { was } from "./before-strings";
import { Pair } from "./parts";
import { OldPermissions, Row, Steps } from "./OnboardingProposal";
import "./before-settings.css";
import "./settings-proposal.css";

const { ai, retention, captureApp: capture, about } = fr;

const TABS = [
  ["general", fr.settings.general],
  ["permissions", fr.settings.permissions],
  ["audio", fr.settings.audio],
  ["ai", fr.settings.ai],
  ["about", fr.settings.about],
] as const;

type Tab = (typeof TABS)[number][0];

/** The top of the Settings page, held on one tab. */
function Frame(props: { tab: Tab; children: JSX.Element }) {
  return (
    <div class="prop-settings-window" role="group" aria-label="Page des réglages">
      <p class="prop-settings-title">{fr.settings.title}</p>
      <Tabs value={props.tab}>
        <TabsList aria-label={fr.settings.sections}>
          <For each={TABS}>{([value, label]) => <TabsTab value={value}>{label}</TabsTab>}</For>
        </TabsList>
      </Tabs>
      {props.children}
    </div>
  );
}

function Menu(props: { label: string; value: string; options: string[] }) {
  return (
    <Select defaultValue={props.value} items={props.options.map((value) => ({ value, label: value }))}>
      <SelectTrigger aria-label={props.label}>
        <SelectValue />
      </SelectTrigger>
      <SelectContent>
        <For each={props.options}>{(value) => <SelectItem value={value}>{value}</SelectItem>}</For>
      </SelectContent>
    </Select>
  );
}

const More = (props: { children: JSX.Element }) => (
  <details class="prop-settings-more">
    <summary>Détails</summary>
    <div>{props.children}</div>
  </details>
);

/* ---------- IA ---------- */

function OldChoice(props: { title: string; on?: boolean; off?: boolean; children?: JSX.Element }) {
  return (
    <div class="option-card" data-selected={props.on ? "" : undefined} data-disabled={props.off ? "" : undefined}>
      <label data-slot="label" class="option-label">
        <Radio value={props.title} disabled={props.off}>
          <RadioIndicator />
        </Radio>
        {props.title}
      </label>
      {props.children}
    </div>
  );
}

function OldAi(props: { strict?: boolean }) {
  return (
    <div class="ai-settings">
      <section class="strict-card">
        <span class="strict-plate">
          <Icon name="shield-check" size={18} />
        </span>
        <div class="strict-text">
          <strong>{ai.strict}</strong>
          <p>{props.strict ? was.ai.strictHelpOn : ai.strictHelpOff}</p>
        </div>
        <span class="strict-state">{props.strict ? was.ai.strictOn : was.ai.strictOff}</span>
        <Switch checked={props.strict} aria-label={ai.strict}>
          <SwitchThumb />
        </Switch>
      </section>
      <section class="ai-step">
        <h3>{ai.speechTitle}</h3>
        <p class="hint">{was.ai.speechHint}</p>
        <RadioGroup value={was.ai.speechLocal} aria-label={ai.speechTitle}>
          <OldChoice title={was.ai.speechLocal} on>
            <div class="prop-settings-old-model">
              <strong>Parakeet TDT 0.6B v3</strong>
              <span class="badge">{fr.models.installed}</span>
              <span class="badge">{was.models.recommended}</span>
            </div>
          </OldChoice>
          <OldChoice title={was.ai.speechCloud} off>
            <p class="hint">{props.strict ? ai.strictBlocks : was.ai.speechCloudNoStt("Google Gemini")}</p>
          </OldChoice>
        </RadioGroup>
      </section>
      <section class="ai-step">
        <h3>{ai.summaryTitle}</h3>
        <p class="hint">{was.ai.summaryHint}</p>
        <RadioGroup value={was.ai.summaryCloud} aria-label={ai.summaryTitle}>
          <OldChoice title={was.ai.summaryCloud} on={!props.strict} off={props.strict}>
            <Show when={props.strict} fallback={
              <>
                <div class="ai-provider">
                  <span class="ai-region">{was.ai.regionUs}</span>
                  <p class="hint">{was.ai.checked("2026-12")}</p>
                  <p class="hint">{ai.googleFree}</p>
                </div>
                <p class="privacy">
                  <Icon name="info" size={14} />
                  {was.ai.privacyText("Google Gemini")}
                </p>
              </>
            }>
              <p class="hint">{ai.strictBlocks}</p>
            </Show>
          </OldChoice>
        </RadioGroup>
      </section>
    </div>
  );
}

function Choice(props: { value: string; title: string; off?: boolean; badge?: string; children?: JSX.Element }) {
  return (
    <div class="prop-settings-choice">
      <label data-slot="label">
        <Radio value={props.value} disabled={props.off}>
          <RadioIndicator />
        </Radio>
        {props.title}
        <Show when={props.badge}>
          <span class="badge">
            {props.badge}
          </span>
        </Show>
      </label>
      <Show when={props.children}>
        <div class="prop-settings-choice-body">{props.children}</div>
      </Show>
    </div>
  );
}

function Ai(props: { strict?: boolean }) {
  const [strict, setStrict] = createSignal(!!props.strict);
  return (
    <>
      <section class="surface prop-settings-strict">
        <div>
          <p class="prop-settings-name">{ai.strict}</p>
          <p class="prop-settings-help">
            {strict() ? ai.strictHelpOn : ai.strictHelpOff}
          </p>
        </div>
        <Switch checked={strict()} onCheckedChange={setStrict} aria-label={ai.strict}>
          <SwitchThumb />
        </Switch>
      </section>

      <p class="prop-settings-section">{ai.speechTitle}</p>
      <RadioGroup class="surface prop-settings-group" defaultValue="local" aria-label={ai.speechTitle}>
        <Choice value="local" title="Précis, sur ce Mac" badge={fr.models.installed}>
          <p class="prop-settings-help">La transcription se fait ici, votre audio n'est pas envoyé.</p>
          <More>
            <p>Parakeet TDT 0.6B v3, de NVIDIA · 673 Mo · licence CC-BY-4.0</p>
            <Button data-size="sm">Supprimer le modèle</Button>
          </More>
        </Choice>
        <Choice value="cloud" title="Avec un fournisseur cloud" off>
          <p class="prop-settings-help">{strict() ? ai.strictBlocks : was.ai.speechCloudNoStt("Google Gemini")}</p>
        </Choice>
        <Choice value="off" title={was.ai.speechOff} />
      </RadioGroup>

      <p class="prop-settings-section">{ai.summaryTitle}</p>
      <Show when={!strict()}>
        <Notice role="status">{ai.googleFree}</Notice>
      </Show>
      <RadioGroup class="surface prop-settings-group" defaultValue="cloud" aria-label={ai.summaryTitle}>
        <Choice value="off" title={was.ai.summaryOff} />
        <Choice value="cloud" title="Rédigé par Google Gemini" off={strict()}>
          <Show
            when={!strict()}
            fallback={<p class="prop-settings-help">Le mode Local Strict bloque Google Gemini : aucun compte rendu n'est rédigé.</p>}
          >
            <p class="prop-settings-help">
              Après l'appel, la transcription et vos notes sont envoyées à Google Gemini. L'audio n'est pas envoyé.
            </p>
            <div class="prop-settings-line">
              <Icon name="lock" size={14} />
              <span>{was.ai.keyInKeychain}</span>
              <Button data-variant="ghost" data-size="sm">
                {ai.replaceKey}
              </Button>
              <Button data-variant="ghost" data-size="sm">
                {ai.removeKey}
              </Button>
            </div>
            <div class="prop-settings-field">
              <span>{was.ai.summaryLanguage}</span>
              <Menu label={was.ai.summaryLanguage} value={ai.languageAuto} options={[ai.languageAuto, "Français", "English"]} />
            </div>
            <More>
              <div class="prop-settings-field">
                <span>Fournisseur</span>
                <Menu label="Fournisseur" value="Google Gemini (AI Studio)" options={["Google Gemini (AI Studio)", "Mistral", was.ai.custom]} />
              </div>
              <div class="prop-settings-field">
                <span>{ai.model}</span>
                <Menu label={ai.model} value="gemini-2.5-flash-lite" options={["gemini-2.5-flash-lite", "gemini-2.5-flash"]} />
              </div>
              <p>{was.ai.regionUs}.</p>
              <p>{was.ai.checked("2026-12")}</p>
            </More>
          </Show>
        </Choice>
      </RadioGroup>

      <p class="prop-settings-section">{ai.semanticTitle}</p>
      <section class="surface">
        <div class="prop-settings-line">
          <p class="prop-settings-help">{ai.semanticHint}</p>
          <Button>
            {fr.models.download}
          </Button>
        </div>
        <More>
          <p>multilingual-e5-small, de Microsoft · 487 Mo · licence MIT</p>
        </More>
      </section>
    </>
  );
}

/* ---------- Général ---------- */

const LANGUAGES = [fr.language.system, "English", "Français"];

/** The language list drawn open, to show how the current choice is marked. */
function Language(props: { proposed?: boolean }) {
  return (
    <section class="settings-step">
      <p class="prop-settings-section">{fr.language.title}</p>
      <p class="hint">{was.language.hint}</p>
      <ul class="prop-settings-menu" aria-label={`${fr.language.title}, liste ouverte`}>
        <For each={LANGUAGES}>
          {(name) => (
            <li data-current={name === "Français" ? "" : undefined}>
              <Show when={props.proposed}>
                <span class="prop-settings-check">
                  <Show when={name === "Français"}>
                    <Icon name="check" size={14} />
                  </Show>
                </span>
              </Show>
              {name}
              <Show when={props.proposed && name === "Français"}>
                <span class="prop-visually-hidden">, choix actuel</span>
              </Show>
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}

/* ---------- Audio ---------- */

function OldAudio(props: { days: string }) {
  const invalid = () => props.days.includes(".");
  return (
    <div class="column">
      <section class="settings-step">
        <h2>{capture.title}</h2>
        <p class="hint">{was.captureApp.help}</p>
        <div class="settings-row">
          <Menu label={capture.title} value={capture.wholeSystem} options={[capture.wholeSystem]} />
          <Button>{capture.refresh}</Button>
        </div>
      </section>
      <section class="settings-step retention">
        <h2>{retention.title}</h2>
        <p class="hint">{was.retention.help}</p>
        <Menu label={retention.keepLabel} value={retention.days} options={[retention.days]} />
        <label>
          {retention.daysLabel}
          <Input value={props.days} />
        </label>
        <label>
          {was.retention.budget}
          <Input />
        </label>
        <p>{invalid() ? retention.wholeNumbers : fr.ai.saved}</p>
      </section>
    </div>
  );
}

function Audio(props: { days: string }) {
  const [days, setDays] = createSignal(props.days);
  const invalid = () => !/^\d+$/.test(days());
  return (
    <>
      <section class="prop-settings-block">
        <p class="prop-settings-section">{capture.title}</p>
        <p>Portez un casque : sinon le micro capte aussi le son de l'appel.</p>
        <div class="prop-settings-line">
          <Menu label={capture.title} value={capture.wholeSystem} options={[capture.wholeSystem, "Zoom", "Google Chrome"]} />
          <Button>{capture.refresh}</Button>
        </div>
        <More>
          <p>
            Seules les applications qui jouent du son en ce moment sont listées. Le choix vaut pour le prochain
            enregistrement, qui ne démarre pas si l'application choisie n'est pas ouverte.
          </p>
        </More>
      </section>
      <section class="prop-settings-block">
        <p class="prop-settings-section">{retention.title}</p>
        <p>Un audio supprimé est perdu. Le texte et les notes restent.</p>
        <Menu label={retention.keepLabel} value={retention.days} options={[retention.forever, retention.days, retention.zeroAudio]} />
        <Field invalid={invalid()}>
          <FieldLabel>{retention.daysLabel}</FieldLabel>
          <div class="prop-settings-line">
            <Input value={days()} onValueChange={setDays} inputmode="numeric" />
            <span class="prop-settings-saved" role="status">
              <Show when={!invalid()}>{fr.ai.saved}</Show>
            </span>
          </div>
          <Show when={invalid()}>
            <FieldError>
              <Icon name="circle-alert" size={14} />
              {retention.wholeNumbers}
            </FieldError>
          </Show>
        </Field>
        <Field>
          <FieldLabel>Espace disque maximal en Go</FieldLabel>
          <Input placeholder="Aucune limite" inputmode="numeric" />
        </Field>
        <More>
          <p>
            S'applique aux réunions enregistrées à partir de maintenant. Au-delà de l'espace maximal, l'audio utilisé le
            moins récemment est supprimé en premier.
          </p>
        </More>
      </section>
    </>
  );
}

/* ---------- Autorisations ---------- */

function Permissions() {
  return (
    <>
      <Steps setup="denied" plain />
      <ul class="surface prop-onboarding-list">
        <Row
          title="Notifications"
          text="Facultatif. Pour l'instant, Followgrid n'envoie qu'une notification d'essai."
          action={<Button>Autoriser…</Button>}
        />
        <Row
          title="Raccourci ⌥⌘R"
          text="Démarrer ou arrêter depuis n'importe quelle application."
          action={null}
        >
          <div class="prop-settings-line">
            <Button aria-pressed="true" data-g-state="Focus">
              Appuyez sur le raccourci (Échap pour annuler)
            </Button>
          </div>
          <p class="prop-onboarding-help">La touche Tabulation quitte la saisie sans rien changer.</p>
        </Row>
      </ul>
    </>
  );
}

/* ---------- Informations ---------- */

const MODES: Record<PrivacyMode, { icon: IconName; title: string; text: string }> = {
  local: { icon: "lock", title: about.modeLocal, text: about.textLocal },
  "cloud-summary": { icon: "triangle-alert", title: about.modeCloudSummary, text: was.about.textCloudSummary },
  "cloud-speech": { icon: "triangle-alert", title: about.modeCloudSpeech, text: was.about.textCloudSpeech },
};

function About(props: { mode: PrivacyMode; proposed?: boolean }) {
  const mode = () => MODES[props.mode];
  const source = "github.com/followgrid/followgrid";
  return (
    <div class="column">
      <section class="settings-step">
        <p class="prop-settings-section">{about.privacy}</p>
        <Show
          when={props.proposed}
          fallback={
            <>
              <p class="privacy-mode prop-settings-line">
                <Icon name="shield-check" size={14} />
                {mode().title}
              </p>
              <p class="hint">{mode().text}</p>
            </>
          }
        >
          <div class="surface prop-settings-strict">
            <Icon name={mode().icon} size={14} />
            <div>
              <p class="prop-settings-name">{mode().title}</p>
              <p class="prop-settings-help">{mode().text}</p>
            </div>
          </div>
        </Show>
      </section>
      <section class="settings-step">
        <p class="prop-settings-section">Followgrid</p>
        <p class="hint">{about.tagline}</p>
        <dl class="about-facts">
          <dt>{about.version}</dt>
          <dd>0.1.0</dd>
          <dt>{about.licence}</dt>
          <dd>Apache-2.0</dd>
          <dt>{about.source}</dt>
          <dd>
            <Show when={props.proposed} fallback={source}>
              <a href={`https://${source}`} target="_blank" rel="noreferrer">
                {source}
              </a>
            </Show>
          </dd>
        </dl>
      </section>
    </div>
  );
}

function Case(props: { label: string; tab: Tab; before: JSX.Element; after: JSX.Element }) {
  return (
    <Pair
      label={props.label}
      before={<Frame tab={props.tab}>{props.before}</Frame>}
      after={<Frame tab={props.tab}>{props.after}</Frame>}
    />
  );
}

export const settings: ProposalSpec = {
  id: "prop-settings",
  title: "Réglages",
  why: "Les mots simples d'abord, les noms de modèles sous « Détails », et chaque phrase sur la confidentialité dit ce qui part vraiment, et vers qui.",
  covers: ["F1", "F9", "F12", "F15", "N7a", "N7b", "N7c", "N7d", "N9c"],
  Body: () => (
    <div class="prop-onboarding-wide">
      <Case label="IA, mode Local Strict désactivé" tab="ai" before={<OldAi />} after={<Ai />} />
      <Case label="IA, mode Local Strict activé" tab="ai" before={<OldAi strict />} after={<Ai strict />} />
      <Case label="Général, liste des langues" tab="general" before={<Language />} after={<Language proposed />} />
      <Case label="Audio, choix enregistré" tab="audio" before={<OldAudio days="30" />} after={<Audio days="30" />} />
      <Case label="Audio, champ invalide" tab="audio" before={<OldAudio days="2.5" />} after={<Audio days="2.5" />} />
      <Case
        label="Autorisations, micro refusé et raccourci en cours de saisie"
        tab="permissions"
        before={<OldPermissions setup="denied" recording />}
        after={<Permissions />}
      />
      <Case label="Informations, tout en local" tab="about" before={<About mode="local" />} after={<About mode="local" proposed />} />
      <Case
        label="Informations, compte rendu cloud"
        tab="about"
        before={<About mode="cloud-summary" />}
        after={<About mode="cloud-summary" proposed />}
      />
      <Case
        label="Informations, transcription cloud"
        tab="about"
        before={<About mode="cloud-speech" />}
        after={<About mode="cloud-speech" proposed />}
      />
    </div>
  ),
};
