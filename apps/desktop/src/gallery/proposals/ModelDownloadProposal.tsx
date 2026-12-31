import { Button } from "@ui-sdk/solid/button";
import type { JSX } from "@solidjs/web";
import { For, Show } from "solid-js";
import { Icon } from "../Icon";
import { fr } from "../../locales/fr";
import { DownloadBar } from "../../main/Models";
import type { ProposalSpec } from ".";
import { was } from "./before-strings";
import { Pair } from "./parts";
import "../../main/model-suggestion.css";
import "./before-banner.css";
import "./model-download-proposal.css";

const { suggestion, models } = fr;

type State = "suggested" | "downloading" | "verifying" | "finished" | "failed";

// 672 780 887 bytes in crates/followgrid-ai/src/catalog.json.
const SIZE = "673 Mo";

/* ---------- Avant: the markup of main/ModelSuggestion.tsx ---------- */

function OldBanner(props: { state: State }) {
  const running = () => props.state === "downloading" || props.state === "verifying";
  const done = () => props.state === "finished";
  const percent = () => (props.state === "verifying" ? 100 : 41);
  return (
    <aside class="model-suggestion" data-finished={done() ? "true" : undefined}>
      <h2>{done() ? suggestion.doneTitle : was.suggestion.title}</h2>
      <p class="hint">{done() ? suggestion.doneBody : was.suggestion.lead(SIZE)}</p>
      <ul class="suggestion-models">
        <li class="suggestion-model" data-state={done() ? "ready" : running() ? "active" : "idle"}>
          <div class="model-head">
            <strong>Parakeet TDT 0.6B v3</strong>
            <span class="model-badge">{done() ? was.suggestion.ready : was.models.groups.stt}</span>
          </div>
          <p>{was.models.why.stt}</p>
          <p class="hint">
            {SIZE} · {models.ram(2)} · CC-BY-4.0
          </p>
          <Show when={running()}>
            <DownloadBar percent={percent()} label={models.progressOf("Parakeet")} />
            <p class="hint">{props.state === "verifying" ? models.verifying : was.models.downloading(41)}</p>
          </Show>
        </li>
      </ul>
      <Show when={running()}>
        <div class="suggestion-overall">
          <DownloadBar percent={percent()} label={was.suggestion.overall("281 Mo", SIZE)} />
          <p class="hint">
            {was.suggestion.overall(props.state === "verifying" ? SIZE : "281 Mo", SIZE)} · {percent()} %
          </p>
        </div>
      </Show>
      <Show when={props.state === "failed"}>
        <p>Le téléchargement a échoué : network error: error sending request</p>
      </Show>
      <div class="model-actions">
        <Show when={!done()} fallback={<Button data-variant="solid">{suggestion.close}</Button>}>
          <Button data-variant="solid" disabled={running()}>
            {suggestion.download}
          </Button>
          <Button disabled={running()}>{suggestion.notNow}</Button>
        </Show>
      </div>
    </aside>
  );
}

/* ---------- Après ---------- */

const TITLES: Record<State, string> = {
  suggested: `Transcription précise, sur ce Mac (${SIZE})`,
  downloading: "Téléchargement de la transcription",
  verifying: "Vérification du fichier…",
  finished: "Tout est prêt",
  failed: "Le téléchargement a échoué.",
};

const Details = (props: { children: JSX.Element }) => (
  <details class="prop-models-more">
    <summary>Détails</summary>
    {props.children}
  </details>
);

function Banner(props: { state: State }) {
  const is = (state: State) => props.state === state;
  return (
    <aside class="surface prop-models-banner" data-failed={is("failed") ? "" : undefined} aria-label={TITLES[props.state]}>
      <p class="prop-models-title" role="status">
        <Show when={is("failed")}>
          <Icon name="circle-alert" size={14} />
        </Show>
        {TITLES[props.state]}
      </p>
      <Show when={is("suggested")}>
        <p class="prop-models-help">Votre audio ne quitte pas ce Mac pour être transcrit. Rien n'est téléchargé sans votre accord.</p>
      </Show>
      <Show when={is("downloading")}>
        <DownloadBar percent={41} label={TITLES.downloading} />
        <p class="prop-models-help">281 Mo sur {SIZE}, environ 2 min</p>
      </Show>
      <Show when={is("verifying")}>
        <DownloadBar percent={100} label={TITLES.verifying} waiting />
        <p class="prop-models-help">Encore un instant avant de pouvoir transcrire.</p>
      </Show>
      <Show when={is("finished")}>
        <p class="prop-models-help">Vos prochaines réunions seront transcrites sur ce Mac.</p>
      </Show>
      <Show when={is("failed")}>
        <p class="prop-models-help">
          Vérifiez votre connexion internet. 281 Mo sont déjà là : le téléchargement reprendra à cet endroit.
        </p>
      </Show>
      <Show when={is("suggested")}>
        <Details>
          <p>Parakeet TDT 0.6B v3, de NVIDIA · licence CC-BY-4.0 · au moins 2 Go de mémoire.</p>
          <p>Le fichier est téléchargé depuis huggingface.co.</p>
        </Details>
      </Show>
      <Show when={is("failed")}>
        <Details>
          <code>network error: error sending request</code>
        </Details>
      </Show>
      <Show when={!is("verifying")}>
        <div class="prop-models-buttons">
          <Show when={is("suggested")}>
            <Button data-variant="ghost">{suggestion.notNow}</Button>
            <Button data-variant="solid">{suggestion.download}</Button>
          </Show>
          <Show when={is("downloading")}>
            <Button>{models.cancel}</Button>
          </Show>
          <Show when={is("finished")}>
            <Button data-variant="solid">{suggestion.close}</Button>
          </Show>
          <Show when={is("failed")}>
            <Button data-variant="ghost">{suggestion.notNow}</Button>
            <Button data-variant="solid">Réessayer</Button>
          </Show>
        </div>
      </Show>
    </aside>
  );
}

const CASES: [State, string][] = [
  ["suggested", "Proposition"],
  ["downloading", "Téléchargement en cours"],
  ["verifying", "Vérification"],
  ["finished", "Terminé"],
  ["failed", "Échec"],
];

/* ---------- The menu bar icon's menu, src-tauri/src/tray.rs ---------- */

const tray = new URL("../../../src-tauri/icons/tray.png", import.meta.url).href;

function TrayMenu(props: { items: (string | null)[] }) {
  return (
    <figure class="prop-models-mac">
      <div class="prop-models-menubar">
        <span class="prop-models-tray">
          <img src={tray} alt="Icône Followgrid dans la barre des menus" />
        </span>
        <span>09:41</span>
      </div>
      <ul class="prop-models-menu" aria-label="Menu de l'icône">
        <For each={props.items}>{(item) => <li data-separator={item === null ? "" : undefined}>{item}</li>}</For>
      </ul>
      <figcaption>Maquette : ce menu est dessiné par macOS. Ceci n'est pas une capture.</figcaption>
    </figure>
  );
}

export const modelsAndMenu: ProposalSpec = {
  id: "prop-models",
  title: "Modèle à télécharger et menu de l'icône",
  why: "Une seule carte, une seule barre de progression et les mots simples d'abord. Le menu de l'icône parle français.",
  covers: ["N6a", "N6b", "N6c", "N6d", "F5", "N4"],
  Body: () => (
    <>
      <For each={CASES}>
        {([state, label]) => <Pair label={label} before={<OldBanner state={state} />} after={<Banner state={state} />} />}
      </For>
      <Pair
        label="Menu de l'icône dans la barre des menus"
        before={<TrayMenu items={["Open Followgrid", "Toggle popover", "Quit"]} />}
        after={<TrayMenu items={["Ouvrir Followgrid", "Afficher le panneau", null, "Quitter"]} />}
      />
    </>
  ),
};
