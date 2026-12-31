import { For } from "solid-js";
import { Icon } from "../components/Icon";
import { Section, Specimen } from "./Section";

const BASE_COLORS = [
  ["surface-canvas", "Fond de page, champs"],
  ["surface-sidebar", "Barre latérale"],
  ["surface-sunken", "Cartes, étiquettes, désactivé"],
  ["border-hairline", "Filets"],
  ["border-strong", "Contour des boutons, des menus et des dialogues"],
  ["text-primary", "Texte, boutons pleins, états actifs"],
  ["text-secondary", "Texte secondaire fort, libellés"],
  ["text-muted", "Aide, placeholders"],
  ["text-disabled", "Désactivé, jamais du texte à lire"],
  ["audio-me", "Produit : ma voix (micro)"],
  ["audio-system", "Produit : audio système, REC"],
  ["sphere-pink", "Empreinte sonore, entre les deux voix"],
  ["sphere-peach", "Empreinte sonore, au fond"],
] as const;

const DERIVED_COLORS = [
  ["border-control", "Bord des champs (3:1)"],
  ["danger", "Suppression définitive d'une réunion"],
  ["success", "Succès (toujours avec icône ou libellé)"],
  ["warning", "Avertissement (toujours avec icône ou libellé)"],
] as const;

const TYPE_ROLES = [
  ["title", "44/48 · 300", "Point projet, Atelier Nord"],
  ["section", "30/33 · 300", "Compte rendu"],
  ["heading", "24/28 · 300", "Transcription"],
  ["lead", "17/27 · 400", "L'équipe confirme la date du 14 décembre."],
  ["text", "15/24 · 400", "La livraison reste le 14 décembre."],
  ["label", "14/20 · 500", "Exporter"],
  ["item", "14/20 · 400", "Copier le compte rendu"],
  ["meta", "13/20 · 400", "42 min, 2 décisions"],
  ["control", "13/20 · 500", "Participants à l'appel"],
  ["caption", "12/16 · 500", "Noté par vous"],
  ["time", "12/16 · Geist Mono", "04:12"],
] as const;

/** The light titles, which take the tighter letter spacing. */
const TITLES: readonly string[] = ["title", "section", "heading"];

const SPACES = [4, 8, 12, 16, 20, 24, 32, 40, 48, 64] as const;

const RADII = [
  ["swatch", "2 · légende"],
  ["kbd", "5 · raccourcis"],
  ["tile", "6 · tuiles, code"],
  ["sm", "8 · petits éléments"],
  ["control", "10 · champs, cartes imbriquées"],
  ["group", "16 · menus, messages"],
  ["panel", "20 · cartes"],
  ["card-lg", "24 · dialogues"],
  ["player", "22 · lecteur"],
  ["pill", "pilule · boutons"],
] as const;

const SHADOWS = ["segment", "player", "player-windows", "menu", "modal"] as const;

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

      <Section id="typographie" title="Typographie" note="Un rôle donne la taille, la graisse et l'interligne. Inter partout, en graisse 300 pour les titres ; Geist Mono pour les horodatages.">
        <ul class="g-type">
          <For each={TYPE_ROLES}>
            {([role, spec, sample]) => (
              <li>
                <span class="g-label">
                  {role} <code>{spec}</code>
                </span>
                <span style={{ font: `var(--type-${role})`, "letter-spacing": TITLES.includes(role) ? "var(--tracking-title)" : undefined }}>
                  {sample}
                </span>
              </li>
            )}
          </For>
        </ul>
      </Section>

      <Section id="formes" title="Espacement, formes et ombres" note="Base de 4px. Rayons : pilule sur les boutons, 10 sur les champs, 20 sur les cartes, 24 sur les dialogues. Une forme emboîtée prend le rayon extérieur moins l'écart.">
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
