# Mnyala Wallet

**Your keys. Your devices.**

A local-first multichain wallet for people who want to manage their own keys and choose which devices share wallet data.

## The name

Write **Mnyala Wallet** on first mention and **Mnyala** thereafter. Keep the opening “Mn” together. The name plays on _menyala_, Indonesian for lighting up. Save the lowercase lettering for the logo and command line.

The project, repository and CLI are called `mnyawa`, short for **Mnya**la **Wa**llet. Use `mnyawa sync` in terminal examples. Name and command availability remain unchecked.

## The mark

Keep the M transparent in every version so the background shows through. Preserve the three tips and the small flame inside the M.

- Use **full-name** in first encounters such as launch screens and project headers. Use **signature** for compact navigation. Use **mark** alone for avatars and small spaces.
- The suffix **light** or **dark** describes the background. Ink and cream are single-color versions for printing or busy surfaces.
- Leave clear space of at least one quarter of the flame height. At widths below 180 px switch from the full name to the signature. Below 100 px use the mark alone.
- Use the square full-bleed icon for systems that apply their own mask. The rounded version is for unmasked placements. For inline SVG, give each gradient a unique ID when combining assets.
- Keep the flame upright. Preserve its proportions and colors. Reserve the contour pattern for large decorative areas away from account details.

## Color and type

The flame moves from Orange at the base through Mango at 56% to Banana at the tips. Use the same three stops for the mark at every size. The [brand colors](colors.css) match the [Mnyala terminal theme](../apps/tui/src/tui/theme.rs).

| Color    | Hex     | Role                                      |
| -------- | ------- | ----------------------------------------- |
| Orange   | #FF7829 | Primary actions and dark-mode accents     |
| Mango    | #FFB529 | Selection and emphasis on dark surfaces   |
| Banana   | #FFE45C | Token rows and bright highlights in dark mode |
| Dark Chocolate | #160E0B | Dark canvas and text on bright fills      |
| Cream    | #FFFEFA | Light canvas and single-color light marks |

In dark mode, use #FAFAFA for primary text and #C4C4C8 for secondary text. Use #251A16 for panels and #352621 for grouped accounts so the rows stand out. In light mode, use Dark Chocolate text on Cream. Darken Orange to #B04000 for accents, use #803000 for emphasis and #635000 for token rows.

Use Dark Chocolate lettering on all three bright fills. Pair state colors with an icon and plain text. Set “mnyala” in Dosis ExtraBold (800) and “WALLET” in spaced Dosis Bold (700). The SVG logos include the letter outlines so they work without installed fonts.

Use Dosis for browser interface text with a system sans-serif fallback, bold for headlines and regular for body copy. Use DejaVu Sans Mono or the platform monospace for commands, amounts and addresses. The browser bundles the Latin subset of Dosis.

## Interface themes and icons

Mnyala Dark is the default. The browser and terminal share the same theme order, names and paired modes. Switching modes keeps the selected palette. Use the original Orange, Mango and Banana flame for the primary identity. In themed layouts, match the full-name logo to the active palette and background.

![Dark and light versions of each Mnyala Wallet theme](Themes.svg)

Each row shows the app icon, name and description on the theme canvas. The five swatches show accent, selection, token, gain and loss colors in that order. Use the selected variants for amounts on a selection background. Keep the sign on gains and losses so color is never the only cue.

The [original app icon](svg/app-icon.svg) remains the default. Each theme also has a rounded SVG in `brand/svg/` and a 1024 × 1024 PNG in `brand/png/`. Both use `variant-<theme ID>-<mode>` as the filename stem. For example, use [Meteor Wallet Dark](svg/variant-meteor-wallet-dark.svg) or [Meteor Wallet Light](png/variant-meteor-wallet-light.png). These are optional exports. Changing the browser theme recolors the [wallet illustration](../apps/browser/src/Artwork.svelte) while the installed icon stays the same.

The [full-name preview](Wordmarks.svg) shows both modes of every theme. The transparent SVG and 1800 × 460 PNG files in `brand/wordmarks/` use the same flame gradient as the matching icon and the theme’s primary text color for the lettering. For example, use [Uniswap Dark](wordmarks/full-name-uniswap-dark.svg) on a dark surface and [Uniswap Light](wordmarks/full-name-uniswap-light.png) on a light one. The browser embeds the [cream mark](svg/mark-cream.svg) in the page as the mask for the wallet illustration. It loads the full name and compact signature from `symbols.svg`. Both inherit the theme’s lettering color and use the same flame gradient. The themed exports stay outside the browser bundle.

The [terminal palettes](../apps/tui/src/tui/theme.rs) define the [catalog](themes.json), [CSS colors](themes.css), [swatch sheet](Themes.svg) and icon and full-name variants. Set `data-theme` to a catalog ID and `data-mode` to `dark` or `light` on the same element. The illustration shares the icon's three gradient colors through `--flame-base`, `--flame-mid` and `--flame-tip`.

After changing the palettes or logo templates, run `node scripts/brand-themes.mjs` from the project root with `rsvg-convert` installed. Run `node scripts/brand-themes.mjs --check` to verify the generated sources and PNG dimensions without rebuilding.

The [network icon sheet](svg/network-icons.svg) pairs each network ID with its logo. Keep the network name visible alongside the logo. Several networks share a ticker or mark. See [source credits](../THIRD_PARTY.md#network-logos).

The [interface icon sheet](svg/ui-icons.svg) doubles as an SVG sprite. Open it to browse all 28 names. The browser build exports the symbols to `symbols.svg` alongside the wordmarks. Use the same symbol for the same action across screens.

- Draw on a 24 × 24 grid with a 1.8-unit stroke, rounded caps and rounded joins. Use `currentColor` so themes control contrast.
- Use 16 px beside labels and 20 px in buttons. Give icon-only buttons an accessible name and hide decorative SVGs from screen readers.
- Keep interface symbols separate from network logos and the Mnyala flame.

## Voice

Keep the personality in the name and the illustrations. Use clear verbs and exact amounts around money. Say what changed, where it happened and what the user can do next.

| Moment               | Suggested copy                                                              |
| -------------------- | --------------------------------------------------------------------------- |
| First launch         | Your keys. Your devices.                                                    |
| Pairing              | Choose what to share with this device.                                      |
| History              | Paste a transaction hash to add it to this device.                          |
| Duplicate            | Already saved on this device.                                               |
| Unknown fee          | Fee unavailable.                                                            |
| Delayed confirmation | Still waiting for confirmation. Check the transaction before sending again. |

The [identity board](Mnyala-Identity.png) shows the palette, logo variants and a proposed terminal layout. Use the [PDF](Mnyala-Identity.pdf) for print.
