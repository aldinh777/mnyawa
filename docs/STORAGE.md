# Data model and migrations

[Home](../README.md) · [Wallet flows](FLOWS.md) · [Sync](SYNC.md)

## Current watch-only profile

The terminal stores `watch.json` in the OS local data directory under `mnyawa` (normally `~/.local/share/mnyawa` on Linux). An absolute `MNYAWA_DATA_DIR` overrides the directory. Version 2 stores a group and wallet name on each watched entry. Both versions contain network slugs and public addresses. The terminal validates and discards legacy balance and price snapshots on open. The next profile edit omits them. Balance, price, 24-hour comparisons and status survive only in memory. Values are decimal integer strings in atomic units and trillionths of a dollar respectively. Times are Unix seconds. Balances use retrieval time and prices use source time.

Opening version 1 assigns **Main / Watch Only** in memory. The next successful profile edit writes version 2. Refreshes do not write the profile. Older clients cannot open version 2. Names are case-sensitive and allow 1–18 ASCII letters, digits, spaces, dots, underscores or hyphens without leading or trailing spaces. These labels stay local.

Treat the plaintext file as sensitive. The client locks the profile, writes a temporary file beside it and replaces the saved file atomically. Unknown versions and invalid records block opening. A failed terminal lookup clears the affected in-memory reading. Test any future migration with version 1 and 2 data before replacing this format.

The interactive terminal stores its color preference in a separate `theme` file beside `watch.json`. It contains only the theme name. Missing, unrecognized or unreadable preferences fall back to Ember. Changing themes leaves wallet data untouched.

The [browser store](../apps/browser/src/store.js) uses IndexedDB database `mnyawa-watch` version 1. The `profiles` store holds a `watch` record with a revision and an array of accounts using the same units and timestamps as the terminal. Each browser entry includes local group and wallet names. The Rust bridge assigns **Main / Watch Only** in memory to legacy entries missing both labels. It rejects incomplete or invalid labels. The next successful profile write persists the names without changing the database version. Each write checks the revision in one transaction. Reload after a conflicting edit in another tab. A failed write probe or unreadable profile blocks imports. The browser stores the theme name under `mnyawa-theme` in localStorage, separately from the terminal preference. Previous `dark` settings open in Ember. Previous `light` settings, missing preferences and unknown names open in Paper. Previewing never writes a preference. If saving fails, the selected theme lasts until reload.

This data is unencrypted and scoped to one origin and browser profile. Clearing site data can delete it. There is no automatic import from `watch.json` or sync between profiles.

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
