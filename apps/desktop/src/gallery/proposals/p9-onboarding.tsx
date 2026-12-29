import { Button } from "@ui-sdk/solid/button";
import { Meter, MeterIndicator, MeterLabel, MeterTrack } from "@ui-sdk/solid/meter";
import type { JSX } from "@solidjs/web";
import { For, Show } from "solid-js";
import { Icon, type IconName } from "../../components/Icon";
import { fr } from "../../locales/fr";
import type { ProposalSpec } from ".";
import { Pair } from "./parts";
import "../../main/permissions.css";
import "./p9-onboarding.css";

const words = fr.permissions;

export type Setup = "new" | "denied" | "ready" | "failed" | "silent";

const meter = (source: "mic" | "system", icon: IconName, name: string) => (
  <Meter data-source={source} value={0}>
    <MeterLabel>
      <Icon name={icon} size={14} />
      {name}
    </MeterLabel>
    <MeterTrack>
      <MeterIndicator />
    </MeterTrack>
  </Meter>
);

/* ---------- Avant: the markup of main/PermissionOnboarding.tsx, held in one state ---------- */

function OldRow(props: { icon: IconName; title: string; text: string; state: string; ok?: boolean; children?: JSX.Element }) {
  return (
    <li class="permission">
      <span class="permission-plate">
        <Icon name={props.icon} size={18} />
      </span>
      <span class="permission-text">
        <strong>{props.title}</strong>
        <span>{props.text}</span>
      </span>
      <span class="badge" data-tone={props.ok ? "status" : undefined}>
        <Show when={props.ok}>
          <Icon name="check" size={12} />
        </Show>
        {props.state}
      </span>
      {props.children}
    </li>
  );
}

export function OldPermissions(props: { setup: Setup; recording?: boolean }) {
  const refused = () => props.setup === "denied" || props.setup === "failed";
  const mic = () => (refused() ? words.denied : props.setup === "new" ? words.notAsked : words.granted);
  const granted = () => mic() === words.granted;
  return (
    <div class="permissions">
      <section class="settings-step">
        <h2>{words.title}</h2>
        <p class="hint">{words.intro}</p>
        <ul class="permission-list">
          <OldRow icon="mic" title={words.microphone} text={words.microphoneText} state={mic()} ok={granted()}>
            <Show when={!granted()}>
              <Button>{words.openSettings}</Button>
            </Show>
          </OldRow>
          <OldRow icon="volume-2" title={words.systemAudio} text={words.systemAudioText} state={words.confirmedByTest}>
            <Button>{words.openSettings}</Button>
          </OldRow>
          <OldRow icon="info" title={words.notifications} text={words.notificationsText} state={words.notAsked}>
            <Button>
              <Icon name="plus" />
              {words.allow}
            </Button>
          </OldRow>
          <OldRow icon="sliders-horizontal" title={words.shortcut("⌥⌘R")} text={words.shortcutText} state={words.active} ok>
            <Button data-variant="ghost">
              <Icon name="pencil" />
              {props.recording ? words.recording : words.edit}
            </Button>
          </OldRow>
        </ul>
      </section>
      <section class="settings-step">
        <h2>{words.levelsTitle}</h2>
        <p class="hint">{words.levelsText}</p>
        <div class="levels">
          {meter("mic", "mic", words.mic)}
          {meter("system", "volume-2", words.system)}
          <div class="levels-foot">
            <p>
              <Show when={props.setup === "ready"}>
                <Icon name="check" size={14} />
                {words.separated}
              </Show>
            </p>
            <Button data-variant="solid">{words.startTest}</Button>
          </div>
        </div>
      </section>
      <Show when={props.setup === "failed"}>
        <div>
          <p>permission denied: audio_test_start</p>
          <Button>{words.openWhatSettings(words.microphone)}</Button>
          <Button>{words.openWhatSettings(words.systemAudio)}</Button>
        </div>
      </Show>
    </div>
  );
}

/* ---------- Après ---------- */

function State(props: { tone?: "ok" | "danger"; children: string }) {
  return (
    <span class={props.tone === "danger" ? "badge p9-danger" : "badge"}>
      <Show when={props.tone}>
        <Icon name={props.tone === "ok" ? "check" : "circle-alert"} size={12} />
      </Show>
      {props.children}
    </span>
  );
}

export function Row(props: { mark: JSX.Element; title: string; badge?: JSX.Element; text: string; action?: JSX.Element; children?: JSX.Element }) {
  return (
    <li class="p9-row">
      <span class="p9-mark" aria-hidden="true">
        {props.mark}
      </span>
      <div class="p9-text">
        <p class="p9-name">
          <strong>{props.title}</strong>
          {props.badge}
        </p>
        <p class="p9-help">{props.text}</p>
      </div>
      <div class="p9-action">{props.action}</div>
      <Show when={props.children}>
        <div class="p9-extra">{props.children}</div>
      </Show>
    </li>
  );
}

/** The three steps: two permissions and the test. In Settings the numbers give way to icons. */
export function Steps(props: { setup: Setup; icons?: boolean }) {
  const refused = () => props.setup === "denied" || props.setup === "failed";
  const mark = (step: number, icon: IconName) => (props.icons ? <Icon name={icon} size={14} /> : step);
  return (
    <ul class="surface p9-list">
      <Row
        mark={mark(1, "mic")}
        title={words.microphone}
        badge={
          refused() ? (
            <State tone="danger">{words.denied}</State>
          ) : props.setup === "new" ? (
            <State>{words.notAsked}</State>
          ) : (
            <State tone="ok">{words.granted}</State>
          )
        }
        text={refused() ? "Sans le micro, votre voix ne sera pas enregistrée." : "Capte votre voix, séparément du son de l'appel."}
        action={
          <Show when={refused()}>
            <Button aria-label="Ouvrir les réglages : microphone">{words.openSettings}</Button>
          </Show>
        }
      />
      <Row
        mark={mark(2, "volume-2")}
        title={words.systemAudio}
        badge={
          props.setup === "ready" ? (
            <State tone="ok">Vérifié par le test</State>
          ) : props.setup === "silent" ? (
            <State tone="danger">Aucun son reçu</State>
          ) : (
            <State>À vérifier avec le test</State>
          )
        }
        text={
          props.setup === "silent"
            ? "Si une vidéo jouait, autorisez l'audio système : sans lui, le son de l'appel ne sera pas enregistré."
            : "Capte le son de l'appel, sans le rejoindre."
        }
        action={
          <Show when={props.setup === "silent"}>
            <Button aria-label="Ouvrir les réglages : audio système">{words.openSettings}</Button>
          </Show>
        }
      />
      <Row
        mark={mark(3, "audio-lines")}
        title="Tester le son"
        text="Parlez, puis lancez une vidéo : chaque ligne doit bouger à son tour. macOS peut alors demander votre accord."
        action={<Button>{props.setup === "ready" || props.setup === "silent" ? "Relancer le test" : words.startTest}</Button>}
      >
        <div class="p9-meters" role="group" aria-label={words.testLevels}>
          {meter("mic", "mic", "Votre micro")}
          {meter("system", "volume-2", "Son de l'appel")}
        </div>
        <Show when={props.setup === "ready"}>
          <p class="p9-done" role="status">
            <Icon name="check" size={14} />
            Votre micro et le son de l'appel sont bien séparés.
          </p>
        </Show>
        <Show when={props.setup === "failed"}>
          <p class="p9-error" role="status">
            <Icon name="circle-alert" size={14} />
            Le test n'a pas pu démarrer. Autorisez le micro, puis réessayez.
          </p>
        </Show>
      </Row>
    </ul>
  );
}

/* ---------- The two screens ---------- */

function OldScreen(props: { setup: Setup }) {
  return (
    <div class="p9-window">
      <div class="p9-old-scroll">
        <div class="onboarding">
          <h1>{fr.onboarding.welcome}</h1>
          <p class="hint">{fr.onboarding.intro}</p>
          <OldPermissions setup={props.setup} />
          <Button data-variant="solid">{fr.onboarding.continue}</Button>
        </div>
      </div>
    </div>
  );
}

function Screen(props: { setup: Setup }) {
  return (
    <div class="p9-window" role="group" aria-label="Premier écran">
      <div class="p9-scroll" tabindex="0" role="group" aria-label="Contenu de la préparation">
        <div>
          <p class="p9-heading" tabindex="-1">
            {fr.onboarding.welcome}
          </p>
          <p class="p9-lead">Deux autorisations et un essai. L'enregistrement se fait sur ce Mac, sans bot dans l'appel.</p>
        </div>
        <Steps setup={props.setup} />
        <p class="p9-section">Plus tard</p>
        <ul class="surface p9-list">
          <Row
            mark={<Icon name="info" size={14} />}
            title={words.notifications}
            text="Pour vous proposer d'enregistrer quand un appel commence."
            action={<Button>{words.allow}</Button>}
          />
          <Row
            mark={<Icon name="sliders-horizontal" size={14} />}
            title="Raccourci ⌥⌘R"
            text="Démarrer ou arrêter depuis n'importe quelle application."
            action={<Button data-variant="ghost">{words.edit}</Button>}
          />
        </ul>
      </div>
      <footer class="p9-foot">
        <p class="p9-help">Vous retrouverez tout dans Réglages &gt; Autorisations.</p>
        <Button data-variant="solid" data-size="lg">
          {props.setup === "denied" || props.setup === "failed" ? "Continuer sans le micro" : fr.onboarding.continue}
        </Button>
      </footer>
    </div>
  );
}

const CASES: [Setup, string][] = [
  ["new", "Rien n'a encore été demandé"],
  ["denied", "Micro refusé"],
  ["ready", "Tout est prêt"],
  ["failed", "Le test ne démarre pas"],
  ["silent", "Le test n'entend pas le son de l'appel"],
];

export const onboarding: ProposalSpec = {
  id: "p9-preparation",
  title: "Préparation du Mac",
  why: "Trois étapes numérotées, un seul bouton noir toujours visible en bas, et ce qui ne sera pas enregistré dit clairement quand une autorisation manque.",
  covers: ["F19", "N1a", "N1b", "N1c", "N1d", "N1e", "N9e (indiqué, pas visible)", "F9"],
  Body: () => (
    <div class="p9-wide">
      <p class="prop-hint">
        Fenêtres de 720 px de haut, la hauteur minimale de l'application ; « Avant » est coupé comme à l'écran. Au clavier,
        la page s'ouvrira avec le focus sur le titre.
      </p>
      <For each={CASES}>
        {([setup, label]) => <Pair label={label} before={<OldScreen setup={setup} />} after={<Screen setup={setup} />} />}
      </For>
    </div>
  ),
};
