import "@followgrid/design-tokens/platform.css";
import { For } from "solid-js";

const COLORS = [
  "surface-canvas", "surface-raised", "surface-sidebar", "surface-sunken",
  "text-primary", "text-secondary", "text-muted", "text-disabled", "text-inverse",
  "border-hairline", "border-strong", "border-control",
  "fill-hover", "fill-selected", "fill-pressed",
  "ink-inverse", "scrim", "focus-ring",
  "audio-me", "audio-me-tint", "audio-system", "audio-system-tint",
  "danger", "danger-hover",
] as const;
const RADII = ["xs", "control", "card", "panel", "pill", "badge", "window", "popover", "os-control"] as const;
const SIZES = [11, 12, 13, 14, 16, 24] as const;
const WEIGHTS = [400, 500, 600] as const;
const ELEVATIONS = ["modal", "float", "popover"] as const;
const MATERIALS = ["chrome-fill", "sidebar-fill", "popover-fill", "edge-highlight", "edge-hairline", "backdrop-blur"] as const;

const read = (name: string) => getComputedStyle(document.documentElement).getPropertyValue(`--${name}`).trim();

export function TokensV1() {
  return (
    <section class="g-section" id="v1" aria-labelledby="v1-title">
      <h2 id="v1-title">Design v1 · jetons</h2>
      <p class="g-note">
        Valeurs du Penpot (ensemble core et ensembles de plateforme). Plateforme active : {document.documentElement.dataset.os ?? "linux (par défaut)"}.
      </p>
      <h3>Couleurs</h3>
      <ul class="g-swatches">
        <For each={COLORS}>
          {(name) => (
            <li class="g-swatch">
              <span class="g-chip" style={{ background: `var(--color-${name})` }} />
              <strong>{name}</strong>
              <code>{read(`color-${name}`)}</code>
            </li>
          )}
        </For>
      </ul>
      <h3>Rayons</h3>
      <ul class="g-swatches">
        <For each={RADII}>
          {(name) => (
            <li class="g-swatch">
              <span class="g-chip" style={{ "border-radius": `var(--radius-${name})`, border: "1px solid var(--color-border-hairline)" }} />
              <strong>{name}</strong>
              <code>{read(`radius-${name}`)}</code>
            </li>
          )}
        </For>
      </ul>
      <h3>Typographie</h3>
      <ul class="g-type">
        <For each={SIZES}>
          {(size) => (
            <li>
              <span class="g-label">
                {size} px <code>{WEIGHTS.join(" · ")}</code>
              </span>
              <span style={{ "font-size": `var(--font-size-${size})` }}>
                <For each={WEIGHTS}>{(w) => <span style={{ "font-weight": w, "margin-right": "1.5em" }}>Followgrid {w}</span>}</For>
              </span>
            </li>
          )}
        </For>
      </ul>
      <h3>Élévations</h3>
      <ul class="g-swatches">
        <For each={ELEVATIONS}>
          {(name) => (
            <li class="g-swatch">
              <span class="g-chip" style={{ "box-shadow": `var(--elevation-${name})`, background: "var(--color-surface-canvas)" }} />
              <strong>{name}</strong>
            </li>
          )}
        </For>
      </ul>
      <h3>Matière de la plateforme</h3>
      <ul class="g-swatches">
        <For each={MATERIALS}>
          {(name) => (
            <li class="g-swatch">
              <strong>{name}</strong>
              <code>{read(`material-${name}`)}</code>
            </li>
          )}
        </For>
      </ul>
    </section>
  );
}
