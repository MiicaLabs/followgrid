import { For } from "solid-js";
import { Icon } from "../components/Icon";
import { Section, Specimen } from "./Section";

const BASE_COLORS = [
  ["surface-canvas", "Fond de page, champs"],
  ["surface-sidebar", "Barre latérale"],
  ["fill-hover", "Survol d'une ligne"],
  ["fill-selected", "Ligne sélectionnée"],
  ["fill-lane", "Pistes : onglets, lecteur, progression"],
  ["fill-track", "Interrupteur coupé"],
  ["scrim", "Voile derrière un dialogue"],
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
  ["warning", "Avertissement (toujours avec icône ou libellé)"],
] as const;

/** The class is written whole: Tailwind only builds the names it reads in the source. */
const TYPE_ROLES = [
  ["text-title", "44/48 · 300", "Point projet, Atelier Nord"],
  ["text-section", "30/33 · 300", "Compte rendu"],
  ["text-heading", "24/28 · 300", "Transcription"],
  ["text-lead", "17/27 · 400", "L'équipe confirme la date du 14 décembre."],
  ["text-base", "15/24 · 400", "La livraison reste le 14 décembre."],
  ["text-label", "14/20 · 500", "Exporter"],
  ["text-item", "14/20 · 400", "Copier le compte rendu"],
  ["text-meta", "13/20 · 400", "42 min, 2 décisions"],
  ["text-control", "13/20 · 500", "Participants à l'appel"],
  ["text-caption", "12/16 · 500", "Noté par vous"],
  ["font-geist-mono text-time", "12/16 · Geist Mono", "04:12"],
] as const;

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
        <h3 class="mt-2 text-control text-text-secondary">Palette</h3>
        <ul class="m-0 grid list-none grid-cols-[repeat(auto-fill,minmax(11rem,1fr))] gap-4 p-0">
          <For each={BASE_COLORS}>
            {([name, role]) => (
              <li class="flex flex-col gap-1">
                <span class="h-14 rounded-sm inset-ring inset-ring-border-hairline" style={{ background: `var(--color-${name})` }} />
                <strong>{name}</strong>
                <code>{tokenValue(name)}</code>
                <span class="text-meta text-text-muted">{role}</span>
              </li>
            )}
          </For>
        </ul>
        <h3 class="mt-2 text-control text-text-secondary">Dérivées</h3>
        <ul class="m-0 grid list-none grid-cols-[repeat(auto-fill,minmax(11rem,1fr))] gap-4 p-0">
          <For each={DERIVED_COLORS}>
            {([name, role]) => (
              <li class="flex flex-col gap-1">
                <span class="h-14 rounded-sm inset-ring inset-ring-border-hairline" style={{ background: `var(--color-${name})` }} />
                <strong>{name}</strong>
                <code>{tokenValue(name)}</code>
                <span class="text-meta text-text-muted">{role}</span>
              </li>
            )}
          </For>
        </ul>
      </Section>

      <Section id="typographie" title="Typographie" note="Un rôle donne la taille, la graisse et l'interligne. Inter partout, en graisse 300 pour les titres ; Geist Mono pour les horodatages.">
        <ul class="m-0 flex list-none flex-col gap-4 p-0">
          <For each={TYPE_ROLES}>
            {([role, spec, sample]) => (
              <li class="flex flex-col gap-1">
                <span class="text-caption text-text-secondary">
                  {role} <code>{spec}</code>
                </span>
                <span class={role}>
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
              <span class="inline-flex flex-col items-start gap-1">
                <span class="block h-4 bg-text-primary" style={{ width: `${space}px` }} />
                <code>{space}</code>
              </span>
            )}
          </For>
        </Specimen>
        <Specimen label="Rayons">
          <For each={RADII}>
            {([name, role]) => (
              <span class="inline-flex flex-col items-start gap-2">
                <span class="block h-12 w-18 bg-surface-sunken" style={{ "border-radius": `var(--radius-${name})` }} />
                <code>{role}</code>
              </span>
            )}
          </For>
        </Specimen>
        <Specimen label="Ombres">
          <For each={SHADOWS}>
            {(name) => (
              <span class="inline-flex flex-col items-start gap-2">
                <span class="block h-12 w-18 bg-surface-sunken" style={{ "box-shadow": `var(--shadow-${name})` }} />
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
              <span class="inline-flex flex-col items-start gap-2">
                <Icon name={name} size={20} />
                <code>{name}</code>
              </span>
            )}
          </For>
          <For each={["play", "pause"] as const}>
            {(name) => (
              <span class="inline-flex flex-col items-start gap-2">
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
