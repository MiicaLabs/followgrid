import "@followgrid/design-tokens/platform.css";
import { For } from "solid-js";

const COLORS = [
  "surface-canvas", "surface-raised", "surface-sidebar", "surface-sunken",
  "text-primary", "text-secondary", "text-muted", "text-disabled", "text-inverse",
  "border-hairline", "border-strong", "border-control",
  "fill-hover", "fill-selected", "fill-pressed",
  "fill-lane", "fill-track", "scrim",
  "audio-me", "audio-me-tint", "audio-system", "audio-system-tint",
  "danger", "danger-hover",
] as const;
const MATERIALS = ["sidebar-fill", "popover-fill", "edge-hairline", "backdrop-blur"] as const;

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
