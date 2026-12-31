# Mnyala Wallet browser animations

[Run the browser wallet](../../README.md#run-the-browser-wallet) · [Acceptance tests](../TESTING.md)

Use the names below when reviewing an effect. The last column gives a search term for its implementation.

## Motion controls

- **Pause animations** in the footer freezes the background and artwork, stops trails and flames, and skips navigation motion. Choose **Resume animations** to continue the loops from where they paused.
- While paused, theme reveals, button feedback, close spins and loading indicators can still animate.
- **Reduced motion** in the system settings also disables those animations. The wallet hides the pause button and switches screens and themes immediately.

## Background

[Page layout](../../apps/browser/src/App.svelte) · [Animation styles](../../apps/browser/src/app.css)

| Effect         | What to look for                                                                                               | Source term          |
| -------------- | -------------------------------------------------------------------------------------------------------------- | -------------------- |
| Gradient drift | Theme colors move slowly across the page, reversing every 16 seconds. The widest glow sits at the bottom left. | `glow-drift`         |
| Ambient embers | Scattered sparks rise and fade over 6–12 seconds. The page uses 24 particles, or 12 at widths up to 700 px.    | `.atmosphere .ember` |
| Contour flow   | Lines behind the welcome artwork drift right in a 24-second loop.                                              | `thread-flow`        |

## Wallet artwork

[Welcome illustration](../../apps/browser/src/Artwork.svelte) · [Animation styles](../../apps/browser/src/app.css)

Above 700 px, the welcome artwork runs on a 5.2-second loop. Hover over the wallet to see the cards fan out independently.

| Effect       | What to look for                                                               | Source term         |
| ------------ | ------------------------------------------------------------------------------ | ------------------- |
| Wallet float | The wallet rises and settles.                                                  | `wallet-float`      |
| Shadow pulse | The shadow changes with the wallet’s height.                                   | `wallet-shadow`     |
| Card lift    | The two cards bob at slightly different times.                                 | `card-lift`         |
| Card fan-out | The cards spread over 480 ms. The front card starts 55 ms after the back card. | `.wallet-hit:hover` |
| Clasp glint  | A highlight moves across the clasp.                                            | `clasp-glint`       |
| Star twinkle | The star shapes around the wallet brighten and shrink in turn.                 | `twinkle`           |

## Cursor and controls

[Cursor and touch events](../../apps/browser/src/CursorTrail.svelte) · [Flame effects](../../apps/browser/src/flames.js) · [Effect styles](../../apps/browser/src/app.css) · [Button transitions](../../apps/browser/src/base.css)

The flame trail stops over text fields and dialogs. Create and Import allow trails and button flames but suppress click bursts. Other seed actions, including **Add account**, disable all three. Focused fields can still light up.

| Effect          | How to see it                                                                                                                           | Source term                   |
| --------------- | --------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------- |
| Trailblaze      | Move the mouse or drag one finger through open space. A short flame follows.                                                            | `.trail-flame`                |
| Trail embers    | Move the pointer. One ember scatters every 48 px and fades over 1.6–2.4 seconds. Up to 24 can appear at once.                           | `.cursor-trail .ember`        |
| Spark burst     | Click or tap open space on the welcome screen. Sixteen sparks fan out over 480 ms without leaving embers. Seed screens suppress bursts. | `spark-burst`                 |
| Button ignition | Hover over an enabled button. Flames appear and flicker along its edge.                                                                 | `ignite`, `button-fire`       |
| Button glow     | Hover over an enabled button to see its outline and halo brighten.                                                                      | `.shell button:enabled:hover` |
| Button press    | Hold an enabled button down. It moves down 1 px.                                                                                        | `button:active`               |
| Field ignition  | Focus a text field to light its top edge. Move focus away to extinguish it.                                                             | `fieldFlames`                 |
| Typing flare    | Type, paste or delete text. The flames grow taller and settle over 360 ms.                                                              | `flare`                       |
| Close spin      | Hover over the circular × on setup screens or in Help. It turns once every 900 ms.                                                      | `close-spin`                  |

## Navigation

[Navigation logic](../../apps/browser/src/App.svelte) · [Slide, glide and theme styles](../../apps/browser/src/base.css)

Choose **Create a new wallet**, **Import recovery phrase** or **Watch a public address**. The content slides and the header and footer glide together over **460 ms**. The background stays in place while its gradient and embers continue moving.

| Effect       | What to look for                                                                                             | Source term                       |
| ------------ | ------------------------------------------------------------------------------------------------------------ | --------------------------------- |
| Setup slide  | The artwork, heading, choices and warning leave to the left. The setup form enters from the right.           | `welcome-slide`, `setup-slide`    |
| Return slide | Press × to bring Welcome back from the left. Press it mid-slide to reverse from the current position.        | `slideAnimations`                 |
| Header glide | The logo glides into place. The theme and mode buttons keep their spacing as the wallet label changes width. | `--logo-offset`, `--tools-offset` |
| Footer glide | The shield, warning, Help and motion button glide together to the center of the new layout.                  | `--footer-offset`                 |
| Theme reveal | Change the theme or mode. A circle expands from the selected control to the farthest corner over 600 ms.     | `theme-reveal`                    |

**Check the glide.** Watch the theme picker and Help button halfway through a slide. Each should stay at full opacity and keep its shape. Only the position changes. Search for `navigation-glide` in the styles and `navigationOffset` in the navigation logic.

**Compact layout.** At 700 px and below, the artwork and wallet label disappear. The heading and choices still slide, and the transparent setup panel lets the background show through.

**Browser fallback.** Without the View Transitions API, content and theme changes are immediate. The header and footer still glide where their positions differ. See `moveNavigationPart`.

## Loading

[Startup styles](../../apps/browser/src/boot.css) · [Wallet loader](../../apps/browser/src/CoreLoading.svelte) · [Indicator styles](../../apps/browser/src/app.css)

Fast loads may finish before the startup effects appear.

| Effect            | When it appears                                                                                               | Source term             |
| ----------------- | ------------------------------------------------------------------------------------------------------------- | ----------------------- |
| Boot fade-in      | The startup screen fades in after 120 ms. If startup still hasn’t finished after 10 seconds, Reload fades in. | `boot-in`               |
| Loading bar slide | A segment takes 900 ms to travel in each direction.                                                           | `boot-slide`            |
| Loader fade-in    | If the wallet tools take longer than 500 ms to load, the gear fades in over 180 ms.                           | `.core-loading.visible` |
| Gear rotation     | The loading gear turns once every 4 seconds.                                                                  | `.gear-wheel`           |
| Flame flicker     | The flame inside the gear changes height and leans.                                                           | `flicker`               |
| Refresh spinner   | A holding’s refresh icon turns once per second while its update is pending.                                   | `.updating svg`         |
