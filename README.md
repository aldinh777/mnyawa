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

Both clients currently watch individual public addresses. Never enter a recovery phrase or private key.

## Run the watch-only browser wallet

With Rust 1.100.0, Bun, npm, Python 3 and just installed, run these commands from the project root.

```sh
rustup target add wasm32-unknown-unknown
just browser
```

Open [Mnyala on localhost](http://127.0.0.1:4173). Name the group and wallet or keep **Main / Watch Only**. Choose one of 30 networks, enter a **public address** and review the providers. **Save and fetch** saves the address locally, then requests its balance and a USD quote. For a price-only Monero lookup, open **Help**.

Switch groups and wallets in the portfolio panel. Use **Edit group** to rename a group, **New wallet** to create a wallet or **Add account** to watch another address or network. **Total Portfolio** covers all wallets. The holdings list shows the selected wallet. Open a holding to see its address and exact balance.

The browser opens saved holdings without contacting providers. Check **Refresh providers** before using a row’s refresh button. It requests that network’s balance and price immediately. Deleting a shared EVM account removes all listed networks in that wallet after confirmation. Some providers may block browser requests. Missing readings are excluded from the total and failed updates preserve earlier readings.

Use the palette button or press **t** outside a form field to preview **Ember**, **Lagoon**, **Midnight** or **Paper**. Choose **Apply theme** to save it in this browser. **Esc** cancels the preview.

The experimental browser profile is unencrypted and separate from the terminal wallet. Use the same browser profile and URL each time. Clearing site data deletes the portfolio. There is no signing or device sync yet. See the [development guide](docs/DEVELOPMENT.md) to rebuild after edits.

## Run the watch-only terminal wallet

Run `just run` or `cargo run --locked` with Rust 1.100.0. In an interactive terminal this opens the full-screen Ratatui interface. The first build may download dependencies.

1. Press **Enter** on **Create wallet**. Name the group and wallet or accept **Main** and **Watch Only**. Confirm the **Watch Only** source. Type a network name or ticker, move with **↑/↓** and press **Enter**.
2. Paste a public address and press **Enter**. Check the address, network and provider names before confirming. Never enter a seed phrase or private key.
3. Type **y** to save the address locally and fetch its native balance, USD price and 24-hour price comparison.

Press **t** on the welcome or portfolio screen to choose a theme. Preview the header and portfolio colors with **↑/↓**, save with **Enter** or cancel with **Esc**. Choose **Ember** (default), **Lagoon** (Hyperliquid-inspired teal and mint), **Midnight** (lilac and blue) or **Paper** (light). The terminal saves your selection locally.

**Opening or switching wallets in the TUI requests fresh balances and prices for the current wallet.** Its public addresses go to the corresponding balance providers. There is no timed refresh. Press **g** to switch groups or **e** to rename the current group. Press **n** for a new wallet, **w** to switch wallets or **i** to add an address to the current wallet. Use **↑/↓** for accounts and **←/→** for networks sharing an EVM address. **Total Portfolio** covers the current wallet. The table hides addresses and shows each network’s balance, unit price and USD balance. The details panel shows the selected asset’s full public address, providers and reading ages. Press **r** to refresh the entire wallet, including every network on shared accounts. **R** is an alias. Press **d** to review account deletion across all listed networks in this wallet. Confirm with **y**. Press **Esc** to go back or **q** on the home screen to quit. Use a terminal at least 50 columns wide and 21 rows tall. Piped input or output uses line prompts, imports into **Main / Watch Only** and fetches on confirmed import or explicit entry refresh only.

After a refresh, **✓** beside a balance or price means the lookup succeeded and **✗** means it failed. The details panel lists the primary provider first and the backup second. Green means success, red means failure and gray means unused. The terminal keeps readings in memory. A failed lookup clears that reading.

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
