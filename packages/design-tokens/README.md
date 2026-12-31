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

`tokens.css` is grouped into shared, website and desktop app tokens. The
**desktop app** uses the neutral palette and the scales listed below, and
`ui-sdk.css` maps them onto ui-sdk. The **website** uses the warm beige palette
(eggshell, warm taupe, stone, ink and their derived names) and its own type,
radius and shadow scales, which the app does not read.
`--color-danger`, `--color-success`, `--color-warning`, the audio colours, the
font families and weights and the motion tokens serve both.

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

`tests/usage.test.ts` reads the desktop app's CSS and TSX and refuses raw
colours, raw font sizes and radii, website tokens and variables defined nowhere.
Use a desktop app token instead, or add one to that group of `tokens.css`.

## Desktop app tokens

| Scale | Names |
| :--- | :--- |
| Colours | `--color-surface-*`, `--color-text-*`, `--color-border-*`, `--color-fill-*`, `--color-audio-*` and the role names next to them |
| Text | `--type-*`, the roles below. `--font-size-*` for the gallery and the two exceptions |
| Spacing | `--space-*`, named by pixel value |
| Radius | `--radius-control`, `card`, `card-lg`, `group`, `panel`, `player`, `pill`, `badge`, and the small `sm`, `tile`, `kbd`, `xs`, `bar`, `swatch` |
| Shadow | `--elevation-*`, plus the per-OS `float` and `popover` in `platform.css` |

### Text roles

Each value is a whole `font`: write `font: var(--type-meta)`, never a size, weight or line height on its own.
`font` resets `font-variant-numeric`, so declare `tabular-nums` after it.

| Token | Size / line, weight | Used for |
| :--- | :--- | :--- |
| `--type-title` | 24/30, 600 | the page title, with `-0.3px` letter spacing |
| `--type-heading` | 16/24, 600 | sections, dialog titles, the live timer, the brand |
| `--type-text` | 14/22, 400 | summary, notes, transcript, fields, empty states |
| `--type-label` | 14/20, 500 | buttons, row titles, settings, cards, navigation |
| `--type-meta` | 13/18, 400 | date and source line, help, snippets, messages |
| `--type-control` | 13/18, 500 | tabs, sub-headings, "Details", speaker names |
| `--type-caption` | 12/16, 500 | days, times, timestamps, badges, counts |

Two exceptions: the key hint (11/16) and code (12/18, Geist Mono). Letter spacing is 0 everywhere else.
Text to read is `--color-text-primary` or `--color-text-secondary`; `--color-text-muted` is for placeholders.
