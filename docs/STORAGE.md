# Data model and migrations

[Home](../README.md) · [Wallet flows](FLOWS.md) · [Sync](SYNC.md)

## Current terminal profile

The terminal stores `watch.json` in the OS local data directory under `mnyawa` (normally `~/.local/share/mnyawa` on Linux). An absolute `MNYAWA_DATA_DIR` overrides the directory. Version 2 stores a group and wallet name on each watched entry. All versions contain network slugs and public addresses. Profiles older than version 7 discard legacy snapshots on open. Comparison quotes and lookup status remain session-only. Values are decimal integer strings in atomic units and trillionths of a dollar respectively. Times are Unix seconds. Balances use retrieval time and prices use source time.

Opening version 1 assigns **Main / Watch Only** in memory. The next ordinary profile edit writes version 2. Older clients cannot open version 2. Names are case-sensitive and allow 1–18 ASCII letters, digits, spaces, dots, underscores or hyphens without leading or trailing spaces. These labels stay local.

Version 3 introduced BIP39 account origins. Derived entries add an origin with a public derivation path and a random 16-byte salt that identifies a separate [encrypted vault](SECURITY.md#experimental-terminal-vault). For TON and Starknet the public origin path includes a space followed by a pinned contract label. Older clients that reject these paths cannot open profiles containing these derived accounts. Existing public entries retain their addresses and have no origin. Version 2 clients cannot open version 3. Keep both files together when backing up. Keep a separate phrase backup for key recovery.

Group edits upgrade older terminal profiles to version 4. The optional `groups` list keeps group names independently of wallets. The menu combines these names with groups from account records, including those from earlier versions. Only empty groups can be removed. Version 4 keeps existing vault references. Older clients cannot read version 4.

Creating an empty wallet, renaming a wallet or deleting an account upgrades the terminal profile to version 5. The optional `wallets` list holds group and wallet name pairs. The menu combines those pairs with account locations so existing wallets remain available. Older clients cannot read version 5. Renaming a wallet updates its account labels without changing vault references. Removing its last account leaves the wallet empty. Deleting an empty wallet preserves its group and any encrypted vault.

Version 6 stores each seed wallet’s group, wallet name and vault salt in `seeds`. An offline [new seed wallet](FLOWS.md#terminal-seed-creation) uses this version and a wallet name pair without any accounts. If saving the profile fails, creation rolls back the metadata and removes the newly installed encrypted file. Profiles from versions 3–5 recover the link from remaining account origins in memory and persist it on the next edit. Conflicting salts block loading. An older wallet already missing all origins cannot recover this link automatically. Renaming or removing the last address preserves the link. Deleting the empty wallet removes the link. Older clients cannot open version 6.

Version 7 persists each address’s last successful native balance and USD unit price in plaintext. A funded seed import or successful refresh upgrades the profile. Earlier clients cannot read version 7. A failed lookup retains the previous value and timestamp. The UI marks cached readings and derived totals with **~**. There is no automatic expiry. Deleting an address removes its readings. Keep this file private.

Version 8 stores the selected EVM network with a `selected_network` flag on its address record. The first saved network selection upgrades the profile. Each wallet can have one marked network per EVM address. Selection follows that record through USD sorting and wallet renames. Deleting the account removes its preference. Earlier clients cannot read version 8.

Version 9 also allows one selected NEAR address per wallet. Saving a NEAR selection upgrades the profile and preserves existing EVM preferences. Grouping uses the wallet location. Each address retains its own balances and signing permissions. Earlier clients cannot read version 9.

Version 10 adds a local `menu` with the active wallet and optional custom ordering. Each reference uses the group and wallet names. The first wallet selection or move saves these preferences. Reordering leaves account records in place. New entries follow the custom order alphabetically. Renames update references and deletion removes them. If the last active wallet is empty or no selection exists, the terminal starts with the first stored account. Earlier clients cannot read version 10.

Moving a terminal wallet across groups saves its position, group membership, account labels, seed reference and active selection in one write. The source group remains available even when empty. Account indices, cached readings and vault identifiers stay unchanged.

Version 11 adds `menu.group_order` on the first group move. The terminal preserves wallet order and the active wallet. Renamed groups keep their positions. New groups follow the saved list in alphabetical order. Earlier clients cannot read version 11.

Version 12 starts when you unlock and add Monero. The wallet saves the row and encrypted restore point before contacting the node. The origin records the vault reference, path, `CakeBip39` derivation and account and subaddress indices (both 0). The encrypted checkpoint holds the restore height, covered indices, next block, up to 65 recent hashes and owned amounts with key images and receipt and spend heights. Expanding coverage requires replay from the restore height. Resume requests the next block and checks its parent against the last saved hash. At the tip it checks the node’s tip hash directly. A mismatch can rewind 64 blocks. A deeper fork requires an explicit restart. The terminal shows each verified block and atomically saves an encrypted checkpoint every 256 blocks. It also saves partial batches on pause, normal exit, scan failure and completion. A crash during a save can require replaying the last batch. Only reaching the tip replaces the plaintext balance. Failed writes restore the previous in-memory profile. Older clients cannot open version 12.

Version 13 starts on the first saved token. Earlier clients cannot open it. Each EVM or Solana account may contain a plaintext `tokens` list with a unique contract or mint ID, symbol, decimals, exact atomic balance and optional USD quote with timestamps. EVM contract IDs use lowercase hex. Solana mint IDs preserve Base58 case. Balance strings support unsigned 256-bit EVM and 64-bit Solana amounts. Comparisons and provider status stay in memory. Renames preserve holdings. Removing an account removes its nested tokens. Failed additions and removals roll back in memory.

Version 14 starts on the first nonzero staking reading or confirmed staking link. Older profiles open without staking data. Earlier clients cannot open version 14. Each optional plaintext `stake` record stores a public link ID where needed and an optional timestamped atomic balance. Zero clears the cached amount. Removing the link clears its balance. Provider URLs and session status are never stored in the record.

Version 15 starts on the first saved NEP-141 token. Earlier clients cannot open it. The same `tokens` list stores each NEAR contract ID under its owning account. Balances are unsigned 128-bit decimal strings. Existing staking records and other tokens are preserved.

Version 16 starts on the first cached HyperCore Spot or Earn position. Earlier clients cannot open it. The plaintext `tokens` list uses `spot:<index>` and `earn:<index>` keys scoped to the Hyperliquid account. The saved decimal scale preserves the precision of the returned amount. The optional Earn flag `included` prevents counting margin supply twice. These entries refresh as a group through Hyperliquid and never queue contract lookups.

Version 17 starts when an account’s token list is folded or a verified Solana mint is saved without a balance. Earlier clients cannot open it. The optional account flag `tokens_collapsed` defaults to false. A token still requires a `balance` field. Only Solana permits explicit `null`, meaning no successful reading yet. A later successful refresh stores the exact amount and timestamp. Portfolio masking and search remain in memory.

The terminal syncs a temporary vault and installs it without replacing an existing file before saving the profile. A failed profile write rolls back new rows and attempts to remove the new vault. A crash between writes can leave an unreferenced encrypted file. Deleting accounts leaves the vault on disk, even after deleting its last entry.

Treat the plaintext file as sensitive. The client locks the profile, writes a temporary file beside it and replaces the saved file atomically. Unknown versions and invalid records block opening. Test any future migration with version 1 and 2 data before replacing this format.

The interactive terminal stores its color preference in a separate `theme` file beside `watch.json`. It stores the theme name and mode on separate lines. Missing, unrecognized or unreadable preferences fall back to Mnyala Dark. Changing themes leaves wallet data untouched.

The [browser store](../apps/browser/src/store.js) uses IndexedDB database `mnyawa-watch` version 3. The upgrade preserves version 1 public records and version 2 encrypted vaults, creating only the missing stores. Older builds cannot reopen the upgraded database. Close older tabs before upgrading. Older clients requesting version 1 cannot reopen an upgraded database. The `profiles` store holds a `watch` record with a revision and an array of accounts using the same units and timestamps as the terminal. Each browser entry includes local group and wallet names. The Rust bridge assigns **Main / Watch Only** in memory to legacy entries missing both labels. It rejects incomplete or invalid labels. The next successful profile write persists the names without changing the database version. The optional menu records ordered groups, wallets within each group and the active pair. Older profiles derive menu order and initial selection from account order. Empty entries survive deletion of the last holding. Legacy selection flags are ignored because the browser shows all EVM networks and NEAR addresses together. A previous quote belongs to its current price and is replaced with it. Each write checks the revision in one transaction. Reload after a conflicting edit in another tab. A failed write probe or unreadable profile blocks imports. The browser stores the theme ID and mode together under `mnyawa-theme` in localStorage, separately from the terminal preference. For example, `gem-wallet:light` selects Gem Wallet Light. Both `light` and `paper` open in Mnyala Light. The old `lagoon` and `midnight` choices open in Hyperliquid Dark and Phantom Dark respectively. The old `dark` and `ember` choices, missing preferences and unknown values open in Mnyala Dark. Each browser theme selection saves immediately. If saving fails, the selected theme lasts until reload.

A browser XMR row links its public primary address and derivation path to one saved seed via `scanId`. Its balance is absent until the first completed scan. The `profiles` store holds [encrypted progress](BROWSER-SECURITY.md#current-controls) under `xmr:<vault id>`. The revision-checked transaction saves the checkpoint and profile together and removes the checkpoint on row deletion. Missing or damaged progress requires a restart. Existing version 3 profiles need no upgrade.

Browser accounts may store a plaintext `stake` object with a public `id` (empty for automatic checks) and a timestamped atomic `balance`. A new link can have no reading yet. Legacy profiles without the object open unchanged. No IndexedDB upgrade is needed. Unlinking clears the object. Failed checks preserve the last saved amount.

EVM, NEAR, Solana and Hyperliquid browser accounts optionally store a plaintext `tokens` array and `tokensCollapsed` preference in the same revision-checked profile. Missing fields mean an empty, expanded list. No database upgrade is required. Each token stores a unique canonical contract or mint, symbol, decimals, exact base-unit string and reading time, plus optional current and previous price readings. A verified Solana mint may have an explicit null balance until its first successful owner lookup. Hyperliquid rows use `spot:<index>` or `earn:<index>`, with an inclusion flag for supplied balances already counted in Spot. A previous-day mark has no independent timestamp and is cleared on a failed reading. Successful refreshes replace each position list independently. Removing an account drops its nested records.

The separate `avatars` store holds local, unencrypted 256 × 256 WebP crops (PNG when the encoder lacks WebP support). Only the rendered pixels are saved. Optional `menu.avatars` entries link each group and wallet pair to a random image ID. The profile revision check covers adding, replacing and removing images. Renames and moves preserve the image ID. Replacement and deletion remove the old blob in the same transaction. Missing or unreadable images fall back to initials. Clearing site data deletes avatars. A recovery phrase does not restore them.

Moving a browser wallet between groups updates its menu position, all account labels and any seed reference in one profile write. The encrypted vault record and cached readings stay unchanged. Drag previews are temporary and only a valid drop saves the order.

The experimental build stores a version byte, 16-byte salt and 73-byte encrypted envelope per seed wallet. The salt in hex identifies the record. The public menu links that ID to a group and wallet. Renaming preserves the ID. Public receiving paths stay with their addresses. A single revision-checked transaction commits the menu and vault change and verifies new bytes before commit. Missing or unlinked records block writes. Keep backups independent of the browser.

Public data is unencrypted and scoped to one origin and browser profile. Clearing site data can delete it. There is no automatic import from `watch.json` or sync between profiles.

## Planned SQLite storage

Use one local SQLite database per profile. Native and browser drivers should share the same logical schema. Keep signing material in a separate vault and exclude vault references from sync.

## Proposed records

| Record             | Identity                                                               | Invariant                                                                            |
| ------------------ | ---------------------------------------------------------------------- | ------------------------------------------------------------------------------------ |
| Network            | Stable protocol namespace and network reference                        | Endpoint changes never change network identity                                       |
| Wallet             | Stable random ID                                                       | Rename and grouping leave identity intact                                            |
| Account            | Stable ID within a wallet                                             | One [account](CHAINS.md#account-types) can span addresses and networks                |
| Account address    | Account, network and canonical address                                | Preserve display form, address type, role and applicable derivation context          |
| Asset              | Network plus native marker or canonical contract, mint or denomination | Never identify by ticker alone                                                       |
| Balance snapshot   | Account and asset                                                      | Keep the last successful amount and timestamp separate from refresh errors.          |
| Market quote       | Asset, quote currency, source and observation time                     | Store exact decimal prices. Missing quotes remain unknown.                           |
| Acquisition cost   | Stable record ID linked to a holding or acquisition                    | Preserve quantity, original cost, currency and provenance. Missing cost is unknown.  |
| Transaction        | Network and canonical hash                                             | One fact record per profile, including status, block identity, time and completeness |
| Transfer           | Transaction plus stable adapter event location and sub-index           | Preserve repeated equal amounts, direction per account and distinct recipients       |
| Account link       | Account and transaction                                                | Multiple owned accounts can point to the same transaction                            |
| Fee component      | Transaction, component ID, asset and payer context                     | Preserve distinct components. Store authoritative totals separately.                 |
| Local send attempt | Random local ID, optional transaction link                             | Persist uncertain state across crashes. Exclude signing payloads from sync.          |
| User annotation    | Stable ID and subject reference                                        | Separate labels, notes and visibility from chain facts                               |
| Sync change        | Device ID and monotonic sequence                                       | Persist record ID, version, operation and deletion markers with the change           |

For EVM logs use a stable location within the transaction receipt. Include a source kind to distinguish a native value, a log and a trace. A block-wide log index can change on re-inclusion. Replace affected projections together when a verified receipt changes.

## Exact amounts and fees

Use nonnegative integer atomic units in the domain and canonical decimal strings at boundaries and in SQLite where values can exceed signed 64-bit range. Validate digits, length and asset precision. Perform arithmetic with bounded integer types appropriate for the chain. Plain SQL text ordering is unsuitable for numeric ranking. Format only for display.

Record the fee asset, payer if known, source, completeness and actual amount. Represent missing values as null. A known zero remains zero. Store estimates separately. Keep fees for failed transactions. Never infer that a recipient paid the sender's fee. Do not add a reported total and its components together or sum amounts across different assets.

For a standard Ethereum execution fee multiply receipt gas used by effective gas price using exact arithmetic. See the [Ethereum receipt fields](https://ethereum.org/en/developers/docs/apis/json-rpc/). This covers execution only. Account for other charges, such as blob or rollup data fees, when applicable. If the total cannot be verified show a partial breakdown and mark the total unavailable.

### Worked fixture

Use synthetic identifiers in the test adapter. The following values describe an ordinary Ethereum execution-only case.

| Field                                       | Expected value                                                      |
| ------------------------------------------- | ------------------------------------------------------------------- |
| Receipt                                     | 65,000 gas used at 2,000,000,000 wei per gas                        |
| Token transfer at position 0                | 1,000,000 units from Alice to Bob                                   |
| Token transfer at position 1                | 1,000,000 units from Alice to Bob again                             |
| Fee                                         | 130,000,000,000,000 wei paid by Alice, or 0.00013 ETH               |
| Sender view                                 | Two token transfers, one fee                                        |
| Recipient view                              | Two token transfers, fee paid by Alice, zero debited to Bob for gas |
| Database after either account imports again | One transaction, two transfers, one execution fee, no extra fetch   |

## Updating and recovering records

- Validate providers before writing. Commit transaction, transfers, fees, account links and any allowed outbox changes together. Use unique constraints and idempotent writes. Never hold the write transaction open during network access.
- A partial response cannot erase a known fee for the same inclusion. If evidence conflicts, retain provenance and flag it for explicit review. On verified reorganization, invalidate stale inclusion-dependent fees, status and transfers together. Keep user notes.
- Index account, network, asset and sort keys for history. Paginate transaction identities before joining transfers. Exclude hidden records only from the intended account view.
- Use numbered migrations and verify foreign keys, row counts, exact amounts and integrity before advancing the schema version. Back up before destructive migrations. Roll back a failure and keep the original accessible. Refuse writes to unknown newer schemas.
- A new nullable field does not invalidate old transactions. Offer explicit repair by missing field or selected hash. Never require reimporting a wallet to add a column. Treat a history export, a sync replica and a key recovery backup as distinct artifacts.
