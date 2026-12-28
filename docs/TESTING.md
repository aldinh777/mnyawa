# Acceptance tests

[Home](../README.md) · [Development](DEVELOPMENT.md) · [Chains](CHAINS.md)

Run `just check` for formatting, lint, tests and local links. The [Ratatui tests](../apps/tui/src/tui/mod.rs) render into a test backend and cover theme preview, cancellation, persistence and save failure at the terminal, group creation, switching and renaming, wallet switching, deletion and cancellation, EVM network selection, keyboard navigation, network search, resizing, import confirmation, table layout at 50, 80 and 130 columns and current-wallet refresh. A simulated worker test checks that switching replaces queued requests and ignores late results from the previous wallet. They also check colored shortcut keys, wrapped addresses, provider colors and reading indicators across all themes, and right-aligned marks on highlighted rows with wrapped 24-hour changes. The [line prompt tests](../apps/tui/tests/watch.rs) use isolated profiles for onboarding, cancellation, invalid addresses, rejection of the old offline shortcut, duplicates and reopen. The [wallet tests](../crates/wallet/src/watch.rs) cover version 1 migration, cross-wallet totals before rounding, deletion rollback, version 2 label validation, locking, partial refresh failures, session-only readings and wallet-scoped market changes. The [network fixtures](../crates/chains/src/fixtures.rs) exercise supported response shapes, quote scopes, 24-hour comparison timestamps and provider identity without live traffic. A passing fixture test does not verify endpoint availability or mainnet correctness.

Run `python3 scripts/check_docs.py` for documentation. It verifies required documents, local Markdown links and brand assets. It does not validate external sources or run wallet tests.

## Browser watch-only checks

Run `just browser-check` to test the bundled WebAssembly with synthetic responses, verify the script policy, simulate denied IndexedDB access and stale writes, and render the Svelte onboarding form and network picker. The storage test uses an in-memory double. WASM tests cover legacy labels, invalid names, group collisions, multi-network deletion, sub-cent values and exact totals.

For interactive checks use `just browser` with a disposable browser profile and block external traffic. Check narrow and desktop layouts, all four themes and keyboard navigation. Press **t**, use arrow keys to preview, then cancel with **Esc**. Apply a theme and reload. Verify that blocked localStorage shows a warning without changing the wallet. The bundle tests check legacy preferences and local icon references. Review a synthetic address and confirm no requests before **Save and fetch**. Block the requests, verify the account remains saved and confirm reload sends no requests. Try duplicate entry, search, masking, clipboard denial, refresh with blocked traffic and removal cancellation. Switch groups and wallets. Rename a group, reload and confirm its wallets and cached readings survive. Check that deleting one shared EVM account leaves other wallets intact. Deny site storage in a fresh profile and confirm that editing the form cannot dismiss the warning or enable saving.

## Live provider checks

Use `just providers` only when you intend to contact public services. This separate test uses synthetic addresses, public protocol fixtures and asset IDs, never a saved watch profile. The terminal progress bar counts completed provider checks, including failures. Shared price checks count once per asset and skipped balances do not count. The results table groups primary and backup endpoints by network, and check (Balance or Price in USD). Terminals show providers in cyan, successes in green, failures in red and skipped checks in yellow. Redirect output or set `NO_COLOR=1` to omit color codes. The totals count networks with at least one successful route per check. It reports the same price results on networks sharing an asset and skips the Monero balance. It exits unsuccessfully when any target lacks a successful lookup for a required capability. An OK confirms a response the parser accepted for that fixture.

Use `just providers trx xrp xlm ada` to retry only those four networks. Their read-only fixtures use the [TRON zero address](https://tronscan.org/address/T9yD14Nj9j7xAB4dbGeiX9h8unkKHxuWwb/transactions), the [XRP name reservation blackhole](https://xrpl.org/docs/concepts/accounts/addresses), the Stellar zero public key and a [Cardano burn script](https://burnada.org/qr/). These addresses exist only in tests. An absent account still fails the balance check.

- DNS failures across unrelated providers point to a local resolver or network access problem. Check from the same environment as the wallet.
- A rate limit, TLS failure, RPC error or invalid response is distinct from a valid zero. A synthetic account may be missing or inactive, so account errors alone do not establish an outage.
- For replacements, check both the exact network and the address or asset returned. Rerun the audit after changing the registry. Never include a personal address, wallet file or credentials in a report.

## First automated scenarios

Use generated test accounts with no funds and synthetic provider fixtures. Capture request counts in memory. No real seeds, private addresses or production profiles. Check both what the user sees and what survives restart.

| Case                 | Action                                                               | Expected result                                                                                 |
| -------------------- | -------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------- |
| Fresh install        | Open with networking unavailable                                     | Empty profile, no required login or peer                                                        |
| Preview              | Type, edit and cancel restore                                        | No requests, saved accounts or retained secret draft                                            |
| Multichain portfolio | Save two same-symbol assets on different networks and reopen offline | Both balances remain distinct and show their last refresh times without network requests        |
| Live valuation       | Change a quote while keeping a saved balance fixed                   | Value changes, balance timestamp stays fixed and no balance or history calls occur              |
| Incomplete valuation | Omit one price and another holding’s acquisition cost                | Label partial totals. The priced holding still contributes to value with unknown profit or loss |
| Portfolio sync       | Pair a second device and share selected preferences and costs        | Shared records survive restart. Credentials stay local and no provider calls occur              |
| Watch                | Save a zero-balance address                                          | Address remains visible without a transaction scan                                              |
| Manual history       | Open history, change asset and page                                  | Zero provider calls. Page 2 starts at transaction 21.                                           |
| Batch input          | Paste A, A, B and a malformed hash with B already saved              | One lookup sequence for A, none for B or bad input. Errors below editable rows.                 |
| Concurrent import    | Submit A in two views                                                | One in-flight lookup per network and hash, one durable transaction                              |
| Network isolation    | Import identical hash text on two networks                           | Independent records with separate fees and account links                                        |
| Shared transfer      | Import the [worked example](STORAGE.md)                              | Two transfers retained, one fee charged to the payer                                            |
| Missing fee          | Import without a receipt and later refresh manually                  | Unknown stays distinct from zero. Existing verified fees survive partial responses.             |
| Revert               | Load a failed execution with a fee                                   | Show failure and charge once, no successful transfer credited                                   |
| Wrong response       | Return a different ID, network or unrelated transaction              | Clear error and no mutation of existing history                                                 |
| Interrupted import   | Cancel mid-batch, simulate disk full or kill the writer              | Completed rows survive. Partial records roll back. Retry only unfinished rows.                  |
| Reorganization       | Change inclusion during explicit refresh                             | Replace stale projections atomically and retain notes                                           |
| Send safety          | Change a destination after review or drop the broadcast response     | New approval required on edit. Uncertain result survives restart without retransmission.        |
| Migration            | Open an older schema, force failure and retry                        | Original records remain. New fields can be added without wallet reimport.                       |
| Sync                 | Disconnect, edit both sides and reconnect                            | [Merge and revocation cases](SYNC.md) pass with no key transfer or history fetch                |

## Platform coverage

- Run the same domain fixtures on native Rust and WASM. Compare exact serialized identities, amounts, fee completeness and errors.
- Check light and dark themes, keyboard-only navigation, narrow phone widths, accessibility text scaling, long hashes, masked balances and correct network labels. Check a small terminal and resized window.
- Exercise browser reload, storage denial, quota exhaustion and blocked RPC access. Confirm no silent storage downgrade or fallback endpoint.
- Exercise native lock, suspend, resume, cancellation and failed OS key storage. Check that previews contain no secrets.
- Keep live integration checks opt-in. Use public fixtures with explicit network scope. Report live results separately from offline tests.

## Evidence to attach

Record feature, platform, network, adapter version, command, fixture identity, observed result, skipped cases and known limits. For a skipped platform keep its capability unverified. Use synthetic data for visual evidence. Update the network matrix only after the relevant checks succeed.
