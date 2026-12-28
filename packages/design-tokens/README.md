# @followgrid/design-tokens

The look shared by every Followgrid interface (desktop app, extension, website),
as CSS custom properties. No build step and no framework: import the
stylesheets you need.

| File | Contents |
| :--- | :--- |
| `tokens.css` | Light theme: colours, typography, spacing, layout, radii, shadows, motion. |
| `ui-sdk.css` | Maps the tokens onto ui-sdk's `--ui-*` theme, pill buttons, focus outline. |
| `platform.css` | Design v1 platform tokens (material, window and popover radii, elevations) for Linux on `:root`, then macOS and Windows under `:root[data-os="macos"]` and `[data-os="windows"]`. |
| `fonts.css` | Bundled Inter Variable and Geist Mono files. No remote request. |

```css
/* An app built on ui-sdk */
@import "@ui-sdk/core/web.css";
@import "@followgrid/design-tokens/fonts.css";
@import "@followgrid/design-tokens/tokens.css";
@import "@followgrid/design-tokens/ui-sdk.css";
```

`ui-sdk.css` is unlayered, so it wins over ui-sdk's `@layer ui-sdk` defaults
whatever the import order.

## Two palettes

`tokens.css` carries two colour palettes. The **desktop app** uses the neutral
one, the design v1 names listed below, and `ui-sdk.css` maps it onto ui-sdk. The
**website** uses the warm beige one (eggshell, warm taupe, stone, ink and their
derived names), which the app does not read. `--color-danger`, `--color-success`
and `--color-warning` serve both.

## Website palette

- **Surfaces:** eggshell is the canvas, warm taupe a card, stone a plate or track.
  Separators are 1px stone hairlines.
- **Text:** ink and graphite everywhere. `smoke` on eggshell only. On taupe, use
  `smoke-strong`, and on stone, `graphite`. `ash` is decoration and disabled
  state, never text to read.
- **Edges:** fields, checkboxes and off switches use `control-edge` (3:1).
  `button-border` only outlines buttons that carry a visible label.

## Rules for both

- **Product colours:** blue is my voice (microphone), orange is system audio and
  the recording light (`--color-audio-*`; the website reads them as
  `violet-spark` and `ember-orange`). They only appear in audio visuals, never on
  a button, link, focus ring, card or interface text.
- **States:** `danger`, `success` and `warning` always come with an icon or a
  label. Validated or executed actions show in ink, not green.
- **Components:** take colours, radii, shadows and durations from the tokens,
  with no hard-coded values.

`tests/contrast.test.ts` checks the WCAG ratios of the palette pairs:
run `pnpm --filter @followgrid/design-tokens test` after changing a colour.

## Design v1 names

`tokens.css` carries the app's tokens: `--color-surface-*`,
`--color-text-*`, `--color-border-*`, `--color-fill-*`, `--color-audio-*`
(my voice and system audio, with tints), `--color-danger-hover`, `--color-scrim`,
`--color-focus-ring`, `--space-*`, `--radius-xs|control|card|panel|pill|badge`,
`--border-*`, `--font-size-*`, `--font-weight-semibold`, `--opacity-*` and
`--elevation-modal`.
