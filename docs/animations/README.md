# Mnyala Wallet browser animations

[Run the browser wallet](../../README.md#run-the-browser-wallet) · [Acceptance tests](../TESTING.md)

Use the names below when reviewing an effect. The last column gives a search term for its implementation.

**Motion controls.** The footer pause button freezes the background and wallet artwork, disables flame effects and skips navigation motion. Theme reveals, button feedback and loading indicators can still animate. The system’s reduced motion setting disables those effects too and hides the pause button.

## Background

[Page layout](../../apps/browser/src/App.svelte) · [Animation styles](../../apps/browser/src/app.css)

| Effect         | What to look for                                                                                               | Source term          |
| -------------- | -------------------------------------------------------------------------------------------------------------- | -------------------- |
| Gradient drift | Theme colors move slowly across the page, reversing every 16 seconds. The widest glow sits at the bottom left. | `glow-drift`         |
| Ambient embers | Scattered sparks rise and fade over 6–12 seconds. The page uses 24 particles, or 12 at widths up to 700 px.    | `.atmosphere .ember` |
| Contour flow   | Lines behind the welcome artwork drift right in a 24-second loop.                                              | `thread-flow`        |

## Wallet artwork

[Welcome illustration](../../apps/browser/src/Artwork.svelte) · [Animation styles](../../apps/browser/src/app.css)

The desktop welcome screen uses a 5.2-second loop. Hover over the wallet to see the cards fan out independently.

| Effect       | What to look for                                                                    | Source term         |
| ------------ | ----------------------------------------------------------------------------------- | ------------------- |
| Wallet float | The wallet rises and settles.                                                       | `wallet-float`      |
| Shadow pulse | The shadow changes with the wallet’s height.                                        | `wallet-shadow`     |
| Card lift    | The two cards bob at slightly different times.                                      | `card-lift`         |
| Card fan-out | Hover tilts the wallet and spreads the cards. Moving away returns them over 480 ms. | `.wallet-hit:hover` |
| Clasp glint  | A highlight moves across the clasp.                                                 | `clasp-glint`       |
| Star twinkle | The star shapes around the wallet brighten and shrink in turn.                      | `twinkle`           |

## Cursor and controls

[Cursor and touch events](../../apps/browser/src/CursorTrail.svelte) · [Flame effects](../../apps/browser/src/flames.js) · [Effect styles](../../apps/browser/src/app.css) · [Button transitions](../../apps/browser/src/base.css)

| Effect          | How to see it                                                                                                             | Source term                   |
| --------------- | ------------------------------------------------------------------------------------------------------------------------- | ----------------------------- |
| Trailblaze      | Move the mouse or drag one finger through open space. A short flame follows.                                              | `.trail-flame`                |
| Trail embers    | Move the pointer. One ember scatters every 48 px and fades over 1.6–2.4 seconds. Up to 24 can appear at once. | `.cursor-trail .ember`        |
| Spark burst     | Click or tap open space on the welcome screen. Sixteen sparks fan out over 480 ms without leaving embers. Seed screens suppress bursts.      | `spark-burst`                 |
| Button ignition | Hover over an enabled button. Flames appear and flicker along its edge.                                                   | `ignite`, `button-fire`       |
| Button glow     | Hover over an enabled button to see its outline and halo brighten.                                                        | `.shell button:enabled:hover` |
| Button press    | Hold an enabled button down. It moves down 1 px.                                                                          | `button:active`               |
| Field ignition  | Focus a text field to light its top edge. Move focus away to extinguish it.                                               | `fieldFlames`                 |
| Typing flare    | Type, paste or delete text. The flames briefly grow taller.                                                               | `flare`                       |
| Close spin      | Open Help and hover over the ×. It turns once every 900 ms.                                                               | `close-spin`                  |

## Navigation

[Navigation logic](../../apps/browser/src/App.svelte) · [Theme transition styles](../../apps/browser/src/base.css)

| Effect        | How to see it                                                                                                      | Source term      |
| ------------- | ------------------------------------------------------------------------------------------------------------------ | ---------------- |
| Setup slide | Choose Create, Import or Watch. The artwork and welcome content slide left as setup enters from the right over 460 ms. Close reverses the slide. | `onboarding-slide` |
| Header glide | The logo and controls glide without stretching or fading. The theme and mode buttons keep their spacing as the wallet label changes. | `navigation-glide` |
| Footer glide | The shield, warning and buttons move together for 460 ms without stretching or fading. | `navigation-glide` |
| Theme reveal  | Change the theme or switch light and dark mode. A circle expands from the control over 600 ms.                     | `theme-reveal`   |


Browsers without view transitions use only the header and footer glide for navigation and apply theme and mode changes instantly.

## Loading

[Startup styles](../../apps/browser/src/boot.css) · [Wallet loader](../../apps/browser/src/CoreLoading.svelte) · [Indicator styles](../../apps/browser/src/app.css)

Fast loads may finish before the startup effects appear.

| Effect            | When it appears                                                                                               | Source term             |
| ----------------- | ------------------------------------------------------------------------------------------------------------- | ----------------------- |
| Boot fade-in      | The startup screen fades in after 120 ms. If startup still hasn’t finished after 10 seconds, Reload fades in. | `boot-in`               |
| Loading bar slide | A segment travels back and forth during startup.                                                              | `boot-slide`            |
| Loader fade-in    | If the wallet tools take longer than 500 ms to load, the gear fades in over 180 ms.                           | `.core-loading.visible` |
| Gear rotation     | The loading gear turns once every 4 seconds.                                                                  | `.gear-wheel`           |
| Flame flicker     | The flame inside the gear changes height and leans.                                                           | `flicker`               |
| Refresh spinner   | A holding’s refresh icon turns once per second while its update is pending.                                   | `.updating svg`         |
