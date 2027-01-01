# @followgrid/design-tokens

The website's design tokens, as CSS custom properties, and the fonts every interface bundles.
No build step and no framework: import the stylesheets you need.

| File | Contents |
| :--- | :--- |
| `tokens.css` | Light theme: colours, typography, layout, radii, shadows, motion. |
| `fonts.css` | Bundled Inter Variable and Geist Mono files. No remote request. |

The **desktop app** has its own theme, in `apps/desktop/src/styles.css`, and does not load `tokens.css`.
The group named "Shared" (state and audio colours, font families, weights, motion) holds the same values
in both files, which a test checks.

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
  label. In the desktop app, red only confirms the deletion of a meeting: an
  error is written in ink. Validated or executed actions show in ink, not green.
- **Components:** take colours, radii, shadows and durations from the tokens,
  with no hard-coded values.

`tests/contrast.test.ts` checks the WCAG ratios of the palette pairs of both themes:
run `pnpm --filter @followgrid/design-tokens test` after changing a colour.

`tests/usage.test.ts` reads the desktop app's CSS and TSX and refuses raw colours, raw text sizes and
radii (in a class too, such as `text-[13px]`), website tokens and variables defined nowhere.
Use a name of the app's theme instead, or add one to it.
