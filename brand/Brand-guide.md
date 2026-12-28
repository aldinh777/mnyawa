# Mnyala Wallet

**Your keys. Your devices.**

A local-first multichain wallet for people who want to manage their own keys and choose which devices share wallet data.

## The name

Write **Mnyala Wallet** on first mention and **Mnyala** thereafter. Keep the opening “Mn” together. The name plays on _menyala_, Indonesian for lighting up. Save the lowercase lettering for the logo and command line.

The project, repository and CLI are called `mnyawa`, short for **Mnya**la **Wa**llet. Use `mnyawa sync` in terminal examples. Name and command availability remain unchecked.

## The mark

The flame has an M cut into its base. The three tips give it a recognizable silhouette even when the wordmark drops away. Keep the M open to the background.

- Use **full-name** in first encounters such as launch screens and project headers. Use **signature** for compact navigation. Use **mark** alone for avatars and small spaces.
- The suffix **light** or **dark** describes the background. Ink and cream are single-color versions for printing or busy surfaces.
- Leave clear space of at least one quarter of the flame height. At widths below 180 px switch from the full name to the signature. Below 100 px use the mark alone.
- Use the square full-bleed icon for systems that apply their own mask. The rounded version is for unmasked placements. For inline SVG, give each gradient a unique ID when combining assets.
- Keep the flame upright. Preserve its proportions and colors. Reserve the contour pattern for large decorative areas away from account details.

## Color and type

| Color    | Hex     | Role                                      |
| -------- | ------- | ----------------------------------------- |
| Charcoal | #171619 | Dark canvas and text on bright buttons    |
| Rice     | #FFF5E6 | Light canvas and primary text on Charcoal |
| Ember    | #FF582D | Primary action fill and brand accents     |
| Mango    | #FFB529 | Highlights on Charcoal                    |

Use Charcoal lettering on Ember and Mango. Pair state colors with an icon and plain text. Reserve the flame gradient for the mark. The custom logotype is outlined in every logo SVG and needs no installed fonts.

Use Adwaita Sans or the system sans-serif for interface text, bold for headlines and regular for body copy. Use DejaVu Sans Mono or the platform monospace for commands, amounts and addresses. Fonts are not bundled.

## Interface themes and icons

[Browser theme colors](themes.css) define the surfaces, text, controls and highlights for Ember, Lagoon, Midnight and Paper. Keep the flame in its original colors. Use the dark-background wordmark for the three dark themes and the light-background wordmark for Paper.

The [interface icon sheet](svg/ui-icons.svg) doubles as an SVG sprite. Open it to browse all 24 names. The browser build embeds its symbols so icons work offline. Use the same symbol for the same action across screens.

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

The identity board shows a proposed terminal experience. It is a design example, not a running product.
