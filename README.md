# mnyawa

![Mnyala Wallet](brand/svg/full-name-light.svg)

**Your keys. Your devices.**

Mnyala Wallet is a planned local-first wallet and personal portfolio tracker. I’m building it because the mobile wallets I tried were always missing one or two networks I use. I want one place to see my balances, their real-time market value and my profit or loss across all my holdings.

I use several devices, so I want to sync my portfolio and preferences between them while keeping my data local and each device usable offline.

The project name and terminal command come from **Mnya**la **Wa**llet.

## Wallet structure

- **Wallet group** — A named collection of wallets.
- **Wallet** — Organizes accounts under one source, such as a recovery phrase, an imported private key or watch-only information.
- **Account** — Tracks holdings through one or more addresses. One account can span compatible networks, with separate balances on each.
- **Asset** — A coin or token on a specific network. A holding is the amount of that asset in an account.
- **Portfolio** — The combined holdings and total value of assets across wallets.

The design covers five overlapping [account types](docs/CHAINS.md#account-types) for tracking holdings and recovering accounts.

Both clients watch public addresses and support experimental BIP39 creation and import. Use disposable test phrases only. Never enter real recovery words in either client. Keep all recovery words out of line prompts and public address fields.

## Run the browser wallet

With Rust 1.100.0, Clang with WebAssembly support, Bun, npm, Python 3 and just installed, run these commands from the project root.

```sh
rustup target add wasm32-unknown-unknown
just browser
```

Open [Mnyala on localhost](http://127.0.0.1:4173). Choose **Watch a public address** and enter a wallet name or keep **Watch Only**. The wallet uses the current group, or **Main** on first setup. Choose one of 30 networks, enter a **public address** and review the providers. **Save and fetch** saves the address locally. Online, it also requests the balance and a USD quote. Offline, refresh after reconnecting.

In a saved browser seed wallet, choose **Add account → Monero** to [scan for XMR](docs/FLOWS.md#browser-monero-scan). This covers only the Cake Wallet BIP39 primary address. Normal refresh updates the XMR price only.

Switch groups and wallets above the total. Choose **Manage** to open **Wallet Management**. Expand a group and select a wallet name to open its portfolio. Drag or tap the dotted handles to reorder entries or move wallets between groups. Only empty wallets and groups can be deleted. Use **Add account** to add a network or address. The USD total and 24-hour change cover the selected wallet. Shared EVM addresses show all saved networks together, including zero balances. Grouped NEAR holdings show one row per address. Select an asset to open its details page. Use **Back to portfolio** or **Esc** to return to the same place in your holdings. Choose **Receive** to scan the QR code or copy the full address. Tokens use their parent account address. **Send** and **Stake** are disabled.

[Browser staking](docs/FLOWS.md#browser-staking) shows **Staked** beneath supported native balances. Eleven networks use the saved address. Six more offer **Link staking** in account details. **Included** marks stake already counted in the balance.

To [track browser tokens](docs/FLOWS.md#browser-tokens), open an EVM, Solana or NEAR holding and choose **Add token**. Enter the ERC-20 contract, Solana mint or NEP-141 contract ID, review the providers and choose **Review token**. If no symbol is available, enter a local token label. Verify the identifier and decimals before selecting **Save token**. Tracked tokens appear under their owning address and refresh with it. Browser SPL lookups share the public address and mint with MoltNode, then Pocket Network on failure. A verified mint can be saved while its balance is unavailable. Saved Hyperliquid accounts show Spot and Earn positions automatically on refresh. Spot HYPE stays on the parent row.

**Opening or switching wallets automatically sends the active wallet’s public addresses to balance providers and asset IDs to price providers.** This includes previously saved wallets. Use the network icon beside refresh to see **Network providers**. Select **Refresh wallet** or select **Refresh account** in holding details. No timed polling. Open an implicit NEAR holding and choose **Check linked names** for a separate FastNEAR lookup. Deleting a shared EVM account removes all listed networks in that wallet after confirmation. Some providers may block browser requests. Missing readings are excluded from the total and failed updates preserve earlier readings.

See the [browser animation guide](docs/animations/README.md) for effect names, triggers and motion controls.

Click the palette button to open the [theme dropdown](brand/Themes.svg). Click a theme to select it. Use the separate sun or moon button to toggle light and dark mode. With the list focused, **↑/↓** changes themes and **←/→** selects dark or light mode. Changes save immediately and spread outward from the button you pressed. With reduced motion enabled, the colors switch instantly. Press **Esc** or click outside to close the dropdown.

Serve the whole `apps/browser/dist/` directory. The page loads `core.wasm` at startup and preloads `vault.wasm` in the background as soon as the core is ready. The first load of each module needs the local server. Browsers can evict cached modules.

The page includes base styles, the default Mnyala palette and the wallet illustration with its flame mask. It fetches component styles, other palettes, Dosis and the remaining images separately from the same server. Interface text uses the system font until Dosis loads. Seed words and addresses keep their monospace font.

`just browser` listens on all IPv4 interfaces. On another device, open `http://192.168.1.5:4173` using your computer’s LAN IP in place of the example. Stop with Ctrl+C. Anyone who can reach the port can load the static app. Each browser keeps its own data. Use disposable data only. On LAN HTTP, an attacker can modify the page in transit and capture recovery words.

Public portfolio data is unencrypted. Seed vaults are encrypted. Browser and terminal profiles are separate. Use the same browser profile and URL each time. Clearing site data deletes the portfolio. There is no signing or device sync yet. See the [development guide](docs/DEVELOPMENT.md) to rebuild after edits.

## Test browser seed wallets

Existing portfolios can access all three options through **New wallet**. Data previously saved on port 4174 stays separate.

**Use disposable test phrases only. Never deposit funds.** Independent review is pending. Choose **Create a new wallet**, **Import recovery phrase** or **Watch a public address**. The browser may evict saved data under storage pressure. The local password protects every seed wallet in this profile. Keep a separate offline backup. Clearing site data deletes the vault.

After import, review the optional index-0 balance scan. Choose **Add account** to preview a receiving address offline. See [browser seed flows](docs/FLOWS.md#experimental-browser-seed-wallets) and [security limits](docs/BROWSER-SECURITY.md).

## Run the terminal wallet

Run `just run` or `cargo run --locked` with Rust 1.100.0. In an interactive terminal this opens the full-screen Ratatui interface. The first build may download dependencies.

Choose **Create wallet** on first launch or press **w** then **a** in a group. Name the wallet and choose a source.

- **Create Seed Phrase Wallet** generates [12 words offline](docs/FLOWS.md#terminal-seed-creation). Set or enter the vault password. Press **u** to reveal the words, write them down in order and press **Enter**. Type the three requested words separated by spaces and press **Enter** to save. The wallet starts empty. Press **Enter** on the highlighted wallet to add its first account.
- **Import Seed Phrase Wallet** accepts an [existing test phrase](docs/FLOWS.md#terminal-bip39-import). Press **e** in the preview to save offline without discovery, or after a scan to keep the wallet empty. Review the [scan scope](docs/CHAINS.md#terminal-bip39-paths) before pressing **y**. Press **s** to save new funded entries and an encrypted vault. The terminal then fetches USD prices and 24-hour comparisons.

The first saved seed wallet sets one password for all seed wallets in this profile, across groups. Each creation, import, derivation and proof requires local authorization. For another account, press **i**, select the network and unlock locally. TON and Starknet prompt for a [contract](docs/CHAINS.md#ton-and-starknet-contract-addresses) before unlock. Review the first unsaved receiving address and press **y** to save it even at zero balance. Press **p** on a supported non-contract derived entry for an offline ownership proof. There is no transaction signing or broadcast.

For [Monero](docs/FLOWS.md#monero-balance), select **Monero** as the first account of a new or imported empty seed wallet or press **i** in a saved seed wallet. Choose a restore height, confirm and unlock. Only the Cake Wallet BIP39 primary address is covered. Import discovery skips XMR, so an existing phrase funded only on Monero still cannot be imported in the TUI.

For a public address, follow these steps.

1. Press **Enter** on **Create wallet**. Name the wallet or accept **Watch Only**. Saving uses the current group or creates **Main** if no groups exist. Press **↓** twice to select **Watch Only Wallet**, then press **Enter**. Type a network name or ticker, move with **↑/↓** and press **Enter**.
2. Paste a public address and press **Enter**. Check the address, network and provider names before confirming. Never enter a seed phrase or private key.
3. Type **y** to save the address locally and fetch its native balance, USD price and 24-hour price comparison.

Press **t** on the welcome or portfolio screen. Use **↑/↓** to browse themes. Press **←** for dark mode or **→** for light mode. The preview updates immediately and keeps the mode as you browse. **Enter** saves the theme and mode locally. **Esc** cancels.

The terminal defaults to Mnyala in dark mode. Each palette below adapts brand colors for terminal contrast. Some variants are original interpretations, including [Jupiter’s light palette](https://docs.jup.ag/user-docs/trade/spot/faq).

| Theme and palette reference | Dark | Light |
| --- | --- | --- |
| Mnyala | Orange, mango and banana on dark chocolate | Burnt orange and banana gold on white |
| [Monero](https://www.getmonero.org/press-kit/) | Orange on graphite | Rust on silver |
| [Binance](https://www.designpieces.com/palette/binance-color-palette-hex-and-rgb/) | Gold on carbon | Bronze on ivory |
| [OKX Wallet](https://web3.okx.com/wallet/x-layer) | Electric lime on black | Leaf green on white |
| [Jupiter](https://www.webdesignhot.com/design.md/jupiter/) | Lime on slate | Olive on pale lime |
| [Near](https://near.com/) | Mint on ink | Ink on mint |
| [Hyperliquid](https://brandfetch.com/hyperliquid.xyz) | Seafoam on deep teal | Teal on sea glass |
| [Gem Wallet](https://gemwallet.com/presskit/) | Ice blue on midnight | Sapphire on snow |
| [Meteor Wallet](https://brandfetch.com/meteorwallet.app) | Periwinkle on indigo | Indigo on mist |
| [Phantom](https://phantom.com/learn/blog/introducing-phantom-s-new-brand-identity) | Lavender on plum | Violet on lilac |
| [Uniswap](https://brandfetch.com/uniswap.org) | Hot pink on graphite | Raspberry on blush |

### Terminal shortcuts

Press **w** for Wallet Management. Groups start expanded and the active wallet is highlighted. Seed wallets have an extra export shortcut.

| Key | Action |
| --- | --- |
| **↑ / ↓** | Highlight an entry |
| **← / →** | Collapse or expand a group. Left on a wallet highlights its group |
| **Shift+↑ / Shift+↓** | Move a group or wallet immediately. At a group boundary the wallet moves into the adjacent group |
| **Enter** | Toggle a group, open a wallet or activate a creation row |
| **a** | Add a wallet to the highlighted group, or add a group on **+ New group** |
| **e** | Rename the highlighted entry |
| **x** | Export the highlighted seed wallet’s phrase after password verification |
| **d / Delete** | Delete an empty group or wallet after confirmation |
| **Esc** | Go back |

For an offline backup, press **w**, highlight a seed wallet and press **x**. Enter its vault password. The numbered grid starts masked. Press **u** to show or hide the words, **c** then **y** to copy, or **Esc** to lock. Clipboard history and terminal recordings may retain the words. The grid locks after 120 seconds.

The terminal saves each move immediately and reopens the last active wallet on launch, even after a move to another group. See [wallet flows](docs/FLOWS.md#onboarding-and-portfolio) for how opening a group selects a wallet.

**Opening or switching wallets requests fresh balances and prices for the current wallet.** Monero refreshes the price only. Other networks send their public addresses to balance providers. There is no timed refresh.

| Portfolio key | Action |
| --- | --- |
| **↑ / ↓** | Select each network, address or token row in order |
| **Enter** | Open the selected asset, token or position. Press **Enter** again for Receive. **Esc** goes back one screen |
| **s** | Link or remove a staking ID where supported. Opens the scan monitor during a Monero scan |
| **a** | Add a token on the selected EVM, Solana or Near Protocol account |
| **← / →** | Switch networks under **[EVM Accounts]** or addresses under **[Near Accounts]** |
| **i** | Add an account to the current wallet |
| **h** | Hide or show portfolio balances and addresses for this session |
| **/** | Search this wallet, including collapsed tokens. Press **Enter** to select a result |
| **Space** | Collapse or expand this account’s token list |
| **r** | Refresh the current wallet. XMR refreshes price only |
| **R** | Refresh the selected account with its tokens, or just the selected token. Hyperliquid positions refresh together |
| **c** | Copy the selected token’s contract or mint from the portfolio |
| **m** | Resume the selected Monero account. Press **r** on the confirmation screen to restart from a new height |
| **d / Delete** | Review removal of the selected token or account. Confirm with **y** |
| **q** | Quit from the home screen |

Inside [account details](docs/FLOWS.md#terminal-account-details), **r** refreshes the selection. Network providers appear at the bottom. **C** copies a token contract or mint. Lowercase **c** and the Receive QR always use the receiving address, including for tokens. Verify the network and any required memo separately.

[Native staking](docs/FLOWS.md#native-staking-in-the-interactive-terminal) appears beneath its network. The interactive terminal checks existing balance providers automatically and asks before using a linked provider. **Included** means the parent already counts those funds.

[Hyperliquid Spot and Earn](docs/FLOWS.md#hyperliquid-in-the-interactive-terminal) refresh automatically under Hyperliquid. Spot HYPE stays on the main row. Portfolio values estimate gross assets before debt.

To [track a token](docs/FLOWS.md#terminal-tokens), select its network, press **a**, paste the ERC-20 address, Solana mint or NEAR contract ID (such as `wrap.near`) and press **Enter**. Verify the address, balance and symbol before pressing **y**. The token appears beneath its network. Removing a token leaves the account intact.

A single network or NEAR address appears as a plain row. The terminal remembers the selected member of each group across restarts. Deleting a shared EVM address removes all its listed networks in that wallet. Deleting a NEAR address removes only that address.

**Total Portfolio** covers the current wallet. The table shows each holding’s balance, unit price and USD value. The details panel shows the selected asset’s full public address, providers and reading ages.

Use a terminal at least 50 columns wide and 21 rows tall. Piped input or output uses line prompts, imports into **Main / Watch Only** and fetches on confirmed import or explicit entry refresh only.

When you use **i** to add a 64-character implicit NEAR address, confirming the import also checks linked names. For an address you already saved, select it and press **n** then **y**. Review funded names with **↑/↓** and press **s** to save them as watch-only entries in the same wallet.

After a refresh, **✓** beside a balance or price means the lookup succeeded and **✗** means it failed. The details panel lists the primary provider first and the backup second. Green means success, red means failure and gray means unused. The terminal saves timestamped balances and prices in plaintext alongside public addresses. **~** marks cached values on reopen or after a failed lookup, including totals that use them.

The table shows the 24-hour price change beside each unit price and the dollar change beside each USD balance. Green shows gains and red shows losses. The total compares current quantities at both sets of prices. It excludes the effects of deposits and withdrawals. A missing comparison shows **n/a**.

Review the listed primary and backup providers before confirming. If the first lookup fails, the wallet can send the same public address to the listed balance backup. Price providers only receive asset requests. To diagnose connectivity using synthetic addresses, run `just providers` and see [provider checks](docs/TESTING.md).

This is an experimental terminal client. The [network guide](docs/CHAINS.md) describes coverage and limits. Local [watch data](docs/STORAGE.md) is unencrypted. The address is visible during confirmation and in the selected asset’s details and may remain in terminal scrollback.

## Planned features

- Each device can work independently. No central wallet server is required.
- You decide which transactions to import. Paste one or more hashes, review transfers and see the fee once per transaction. The wallet also records its own sends.
- Pairing devices is optional. You choose what to share. Signing keys stay local.
- Desktop, Android, browser and terminal share the same Rust wallet rules.

## Start here

| I want to…                                    | Read                                                                              |
| --------------------------------------------- | --------------------------------------------------------------------------------- |
| Understand why Mnyala exists                 | [Product goals](docs/PRODUCT.md)                                                  |
| Build and test the workspace                       | [Development guide](docs/DEVELOPMENT.md)                                          |
| Understand platforms and module boundaries    | [Architecture](docs/ARCHITECTURE.md)                                              |
| Review the 31 planned network and coin pairs  | [Chain roadmap](docs/CHAINS.md)                                                   |
| Implement onboarding, receive, import or send | [Wallet flows](docs/FLOWS.md)                                                     |
| Store fees, transfers and migration data      | [Data model](docs/STORAGE.md)                                                     |
| Pair devices and resolve conflicts            | [Peer sync](docs/SYNC.md)                                                         |
| Review signing, privacy and recovery          | [Security](docs/SECURITY.md)                                                      |
| Verify a change before shipping               | [Acceptance tests](docs/TESTING.md)                                               |
| Work as a coding agent                        | [Agent instructions](AGENTS.md)                                                   |
| Use the visual identity                       | [Brand guide](brand/Brand-guide.md) · [Identity board](brand/Mnyala-Identity.pdf) |

Run `python3 scripts/check_docs.py` from this directory to check the guide links offline.

## Decisions and proposals

Portfolio coverage drives network priorities. Local-first storage, manual history import, optional peer sync and the platform targets are product decisions. The [portfolio targets](docs/CHAINS.md) define the planned coverage. Rollout order remains open. Module names, release stages and transport choices are proposals. Record changes in the relevant guide. No software license has been selected yet.
