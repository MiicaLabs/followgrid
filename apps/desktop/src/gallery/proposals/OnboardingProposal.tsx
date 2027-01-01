import { Button } from "@ui-sdk/solid/button";
import { Meter, MeterIndicator, MeterLabel, MeterTrack } from "@ui-sdk/solid/meter";
import type { JSX } from "@solidjs/web";
import { For, Show } from "solid-js";
import { Icon, type IconName } from "../Icon";
import { fr } from "../../locales/fr";
import type { ProposalSpec } from ".";
import { was } from "./before-strings";
import { Pair } from "./parts";
import "./before-settings.css";
import "./onboarding-proposal.css";

const words = fr.permissions;

export type Setup = "new" | "denied" | "ready" | "failed" | "silent";

const meter = (source: "mic" | "system", name: string, icon?: IconName) => (
  <Meter data-source={source} value={0}>
    <MeterLabel>
      <Show when={icon}>{(glyph) => <Icon name={glyph()} size={14} />}</Show>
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
        <h2>{was.permissions.title}</h2>
        <p class="hint">{was.permissions.intro}</p>
        <ul class="permission-list">
          <OldRow icon="mic" title={was.permissions.microphone} text={words.microphoneText} state={mic()} ok={granted()}>
            <Show when={!granted()}>
              <Button>{words.openSettings}</Button>
            </Show>
          </OldRow>
          <OldRow icon="volume-2" title={was.permissions.systemAudio} text={words.systemAudioText} state={was.permissions.confirmedByTest}>
            <Button>{words.openSettings}</Button>
          </OldRow>
          <OldRow icon="info" title="Notifications" text="Facultatif. Pour l'instant, Followgrid n'envoie qu'une notification d'essai." state={words.notAsked}>
            <Button>
              <Icon name="plus" />
              Autoriser…
            </Button>
          </OldRow>
          <OldRow icon="sliders-horizontal" title={`Raccourci global ${"⌥⌘R"}`} text="Démarrer ou arrêter l'enregistrement depuis n'importe quelle application." state="Actif" ok>
            <Button data-variant="ghost">
              <Icon name="pencil" />
              {props.recording ? was.permissions.recording : "Modifier"}
            </Button>
          </OldRow>
        </ul>
      </section>
      <section class="settings-step">
        <h2>{was.permissions.levelsTitle}</h2>
        <p class="hint">{was.permissions.levelsText}</p>
        <div class="levels">
          {meter("mic", was.permissions.mic, "mic")}
          {meter("system", was.permissions.system, "volume-2")}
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
          <Button>{was.permissions.openWhatSettings(was.permissions.microphone)}</Button>
          <Button>{was.permissions.openWhatSettings(was.permissions.systemAudio)}</Button>
        </div>
      </Show>
    </div>
  );
}

/* ---------- Après ---------- */

function State(props: { tone?: "danger"; children: string }) {
  return (
    <span class={props.tone === "danger" ? "badge prop-onboarding-danger" : "badge"}>
      <Show when={props.tone === "danger"}>
        <Icon name="circle-alert" size={14} />
      </Show>
      {props.children}
    </span>
  );
}

export function Row(props: { mark?: number; title: string; badge?: JSX.Element; text: string; action?: JSX.Element; children?: JSX.Element }) {
  return (
    <li class="prop-onboarding-row" data-numbered={props.mark ? "" : undefined}>
      <Show when={props.mark}>
        <span class="prop-onboarding-mark" aria-hidden="true">
          {props.mark}
        </span>
      </Show>
      <div class="prop-onboarding-text">
        <p class="prop-onboarding-name">
          <strong>{props.title}</strong>
          {props.badge}
        </p>
        <p class="prop-onboarding-help">{props.text}</p>
      </div>
      <div class="prop-onboarding-action">{props.action}</div>
      <Show when={props.children}>
        <div class="prop-onboarding-extra">{props.children}</div>
      </Show>
    </li>
  );
}

/** The three steps: two permissions and the test. Settings has the same rows without numbers. */
export function Steps(props: { setup: Setup; plain?: boolean }) {
  const refused = () => props.setup === "denied" || props.setup === "failed";
  const mark = (step: number) => (props.plain ? undefined : step);
  return (
    <ul class="surface prop-onboarding-list">
      <Row
        mark={mark(1)}
        title="Votre micro"
        badge={
          refused() ? (
            <State tone="danger">{words.denied}</State>
          ) : props.setup === "new" ? (
            <State>{words.notAsked}</State>
          ) : (
            <State>{words.granted}</State>
          )
        }
        text={refused() ? "Sans le micro, votre voix ne sera pas enregistrée." : "Capte votre voix, séparément du son de l'appel."}
        action={
          <Show when={refused()}>
            <Button aria-label="Ouvrir les réglages : votre micro">{words.openSettings}</Button>
          </Show>
        }
      />
      <Row
        mark={mark(2)}
        title="Son de l'appel"
        badge={
          props.setup === "ready" ? (
            <State>Vérifié par le test</State>
          ) : props.setup === "silent" ? (
            <State tone="danger">Aucun son reçu</State>
          ) : (
            <State>À vérifier avec le test</State>
          )
        }
        text={
          props.setup === "silent"
            ? "Si une vidéo jouait, autorisez « Audio système » dans macOS : sans cela, ce son ne sera pas enregistré."
            : "Autorisation « Audio système » de macOS. L'appel n'est pas rejoint."
        }
        action={
          <Show when={props.setup === "silent"}>
            <Button aria-label="Ouvrir les réglages : son de l'appel">{words.openSettings}</Button>
          </Show>
        }
      />
      <Row
        mark={mark(3)}
        title="Tester le son"
        text="Parlez, puis lancez une vidéo : chaque ligne doit bouger à son tour. macOS peut alors demander votre accord."
        action={<Button>{props.setup === "ready" || props.setup === "silent" ? "Relancer le test" : words.startTest}</Button>}
      >
        <div class="prop-onboarding-meters" role="group" aria-label={was.permissions.testLevels}>
          {meter("mic", "Votre micro")}
          {meter("system", "Son de l'appel")}
        </div>
        <Show when={props.setup === "ready"}>
          <p class="prop-onboarding-done" role="status">
            Votre micro et le son de l'appel sont bien séparés.
          </p>
        </Show>
        <Show when={props.setup === "failed"}>
          <p class="prop-onboarding-error" role="status">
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
    <div class="prop-onboarding-window">
      <div class="prop-onboarding-old-scroll">
        <div class="onboarding">
          <h1>{fr.onboarding.welcome}</h1>
          <p class="hint">{was.onboarding.intro}</p>
          <OldPermissions setup={props.setup} />
          <Button data-variant="solid">{fr.onboarding.continue}</Button>
        </div>
      </div>
    </div>
  );
}

function Screen(props: { setup: Setup }) {
  return (
    <div class="prop-onboarding-window" role="group" aria-label="Premier écran">
      <div class="prop-onboarding-scroll" tabindex="0" role="group" aria-label="Contenu de la préparation">
        <div>
          <p class="prop-onboarding-heading" tabindex="-1">
            {fr.onboarding.welcome}
          </p>
          <p class="prop-onboarding-lead">Deux autorisations et un essai. L'enregistrement se fait sur ce Mac, sans bot dans l'appel.</p>
        </div>
        <Steps setup={props.setup} />
        <p class="prop-onboarding-section">Plus tard</p>
        <ul class="surface prop-onboarding-list">
          <Row
            title="Notifications"
            text="Facultatif. Pour l'instant, Followgrid n'envoie qu'une notification d'essai."
            action={<Button>Autoriser…</Button>}
          />
          <Row
            title="Raccourci ⌥⌘R"
            text="Démarrer ou arrêter depuis n'importe quelle application."
            action={<Button data-variant="ghost">Modifier</Button>}
          />
        </ul>
      </div>
      <footer class="prop-onboarding-foot">
        <p class="prop-onboarding-help">Vous retrouverez tout dans Réglages &gt; Autorisations.</p>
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
  id: "prop-onboarding",
  title: "Préparation du Mac",
  why: "Trois étapes numérotées, un seul bouton noir toujours visible en bas, et ce qui ne sera pas enregistré dit clairement quand une autorisation manque.",
  covers: ["F19", "N1a", "N1b", "N1c", "N1d", "N1e", "N9e (indiqué, pas visible)", "F9"],
  Body: () => (
    <div class="prop-onboarding-wide">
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
