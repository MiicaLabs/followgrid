import { For } from "solid-js";
import { Icon } from "../components/Icon";
import { Section, Specimen } from "./Section";

const BASE_COLORS = [
  ["surface-canvas", "Fond de page, cartes"],
  ["surface-sidebar", "Barre latérale, bandeaux"],
  ["surface-sunken", "Plaques d'icône, désactivé"],
  ["border-hairline", "Filets, contour des boutons"],
  ["border-strong", "Pistes"],
  ["text-primary", "Texte, boutons pleins, états actifs"],
  ["text-secondary", "Texte secondaire fort, libellés"],
  ["text-muted", "Aide, placeholders"],
  ["text-disabled", "Désactivé, jamais du texte à lire"],
  ["audio-me", "Produit : ma voix (micro)"],
  ["audio-system", "Produit : audio système, REC"],
] as const;

const DERIVED_COLORS = [
  ["border-control", "Bord des cases et boutons radio (3:1)"],
  ["danger", "Erreur, suppression"],
  ["success", "Succès (toujours avec icône ou libellé)"],
  ["warning", "Avertissement (toujours avec icône ou libellé)"],
] as const;

// Only what the v1 section above does not show.
const TYPE_SCALE = [
  ["32", "300 · Waldenburg", "Chaque fait renvoie à son audio"],
  ["20", "500 · Waldenburg", "Le produit propose, vous décidez"],
  ["12-5", "400 · Inter", "Aucun participant n'est ajouté à l'appel."],
  ["mono", "13 · Geist Mono", "04:12 · followgrid://play/m1?t=252"],
] as const;

const SPACES = [4, 8, 12, 16, 20, 24, 32, 40, 48, 64, 96] as const;

const RADII = [
  ["swatch", "2 · légende"],
  ["bar", "3 · barre de parole"],
  ["kbd", "5 · raccourcis"],
  ["tile", "6 · tuiles, code"],
  ["sm", "8 · petits éléments"],
  ["control", "10 · champs, cartes imbriquées"],
  ["group", "12 · menus, toasts"],
  ["panel", "16 · cartes"],
  ["card-lg", "20 · dialogues"],
  ["player", "22 · lecteur"],
  ["pill", "pilule · boutons"],
] as const;

const SHADOWS = ["card", "toolbar", "toast", "player", "player-macos", "player-windows", "segment", "knob", "focus"] as const;

function tokenValue(name: string): string {
  return getComputedStyle(document.documentElement).getPropertyValue(`--color-${name}`).trim();
}

/** Colours, type, shapes and icons. */
export function Foundations() {
  return (
    <>
      <Section id="couleurs" title="Couleurs" note="Le bleu et l'orange n'apparaissent que dans les visuels audio : jamais sur un bouton, un lien ou du texte.">
        <h3>Palette</h3>
        <ul class="g-swatches">
          <For each={BASE_COLORS}>
            {([name, role]) => (
              <li class="g-swatch">
                <span class="g-chip" style={{ background: `var(--color-${name})` }} />
                <strong>{name}</strong>
                <code>{tokenValue(name)}</code>
                <span class="g-note">{role}</span>
              </li>
            )}
          </For>
        </ul>
        <h3>Dérivées</h3>
        <ul class="g-swatches">
          <For each={DERIVED_COLORS}>
            {([name, role]) => (
              <li class="g-swatch">
                <span class="g-chip" style={{ background: `var(--color-${name})` }} />
                <strong>{name}</strong>
                <code>{tokenValue(name)}</code>
                <span class="g-note">{role}</span>
              </li>
            )}
          </For>
        </ul>
      </Section>

      <Section id="typographie" title="Typographie" note="Waldenburg (titres) retombe sur Inter ; Inter pour l'interface ; Geist Mono pour les horodatages et les valeurs.">
        <ul class="g-type">
          <For each={TYPE_SCALE}>
            {([name, spec, sample]) => (
              <li>
                <span class="g-label">
                  {name === "mono" ? name : `${name.replace("-", ",")} px`} <code>{spec}</code>
                </span>
                <span class="g-type-sample" data-type={name}>
                  {sample}
                </span>
              </li>
            )}
          </For>
        </ul>
      </Section>

      <Section id="formes" title="Espacement, formes et ombres" note="Base de 4px. Rayons : pilule sur les boutons, 10 sur les champs, 16 sur les cartes, 20 sur les dialogues. Une forme emboîtée prend le rayon extérieur moins l'écart.">
        <Specimen label="Espacement">
          <For each={SPACES}>
            {(space) => (
              <span class="g-space">
                <span class="g-space-bar" data-space={space} />
                <code>{space}</code>
              </span>
            )}
          </For>
        </Specimen>
        <Specimen label="Rayons">
          <For each={RADII}>
            {([name, role]) => (
              <span class="g-box">
                <span class="g-box-shape" style={{ "border-radius": `var(--radius-${name})` }} />
                <code>{role}</code>
              </span>
            )}
          </For>
        </Specimen>
        <Specimen label="Ombres">
          <For each={SHADOWS}>
            {(name) => (
              <span class="g-box">
                <span class="g-box-shape" style={{ "box-shadow": `var(--elevation-${name})` }} />
                <code>{name}</code>
              </span>
            )}
          </For>
        </Specimen>
      </Section>

      <Section id="icones" title="Icônes" note="Une icône reste sur un bouton sans texte ou pour un état à remarquer. Lucide, un seul trait ; 16 px sur les boutons, 14 pour les états.">
        <Specimen label="Icônes de l'application">
          <For each={["search", "panel-left", "ellipsis", "pencil", "x", "rotate-ccw", "lock", "check", "circle-alert", "triangle-alert"] as const}>
            {(name) => (
              <span class="g-box">
                <Icon name={name} size={20} />
                <code>{name}</code>
              </span>
            )}
          </For>
          <For each={["play", "pause"] as const}>
            {(name) => (
              <span class="g-box">
                <Icon name={name} size={20} filled />
                <code>{name} (plein)</code>
              </span>
            )}
          </For>
        </Specimen>
      </Section>
    </>
  );
}
