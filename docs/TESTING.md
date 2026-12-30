# Acceptance tests

[Home](../README.md) · [Development](DEVELOPMENT.md) · [Chains](CHAINS.md)

Run `just check` for formatting, lint, tests and local links. For documentation alone, run `just docs`. It checks required documents, local Markdown links and brand assets. It skips external sources and wallet tests.

## Offline terminal checks

| Test suite | Coverage |
| --- | --- |
| [Terminal](../apps/tui/src/tui/mod.rs) | P&L contrast of at least 4.5:1 on normal, grouped, panel and selected backgrounds, single-list theme previews, scrolling, mode switching, saved theme and mode, legacy name-only preferences, keyboard navigation, search, import confirmation, protected deletion and layouts at 50, 80 and 130 columns |
| [Account details](../apps/tui/src/tui/details.rs) | Public path without vault access, watch-only fallback, address-only copy success and failure, centered QR modules with both border sizes in both modes of every terminal theme at 50, 80 and 130 columns, full-height QR, wallet above and address below in both modes, duplicated columns at unchanged height, resize and toggle back |
| [Token and Monero confirmations](../apps/tui/src/tui/view/confirmation.rs) | Separate owner and token addresses, exact amounts, missing quotes, local labels, scan privacy, restart warning and actions at 50, 80 and 130 columns |
| [Portfolio](../apps/tui/src/tui/view.rs) | Provider colors, reading indicators, wrapped changes, selected rows and scan progress |
| [Background refresh](../apps/tui/src/tui/live.rs) | Switching wallets replaces queued requests and ignores late results |
| [Line prompts](../apps/tui/tests/watch.rs) | Onboarding, cancellation, invalid addresses, rejection of the old offline shortcut, duplicates and reopen |
| [Wallet](../crates/wallet/src/watch.rs) | Profile migrations, locking, exact totals, USD ordering, cached readings, partial failures and rollback |
| [Token RPC](../crates/chains/src/provider/token.rs), [storage](../crates/wallet/src/watch/tokens.rs) and [TUI](../apps/tui/src/tui/tokens.rs) | Run `just test token_` for EVM, Solana and NEAR fixtures, migrations from versions 12 and 14, rollback, duplicate checks, cached totals, scrolling and removal |
| [NEAR names](../crates/wallet/src/watch/names.rs) | Funded names, duplicates, zero balances, incomplete results, cancellation, rollback and watch-only status after reopen |
| [Monero](../crates/chains/src/monero/tests.rs) | Cake BIP39 vector, legacy and encrypted payments, spent outputs, duplicate keys, ordered parallel scanning, adaptive batch sizing, recovery and contiguous downloads to the tip, streamed download sizes with and without a known total, four-batch buffering, refill and rewind, live worker counts, [scan monitor layout](../apps/tui/src/tui/view/monitor.rs) at 50 × 21, short responses, provider failures, mid-batch cancellation, next-block resume, unchanged tip, malformed batches and reorganization |
| [Monero cache](../crates/wallet/src/watch/vault/monero.rs) | Version 11 migration, wrong password, damaged checkpoint, 256-block save interval, pause and reopen, write rollback, price-only refresh targets and deletion |
| [Network fixtures](../crates/chains/src/fixtures.rs) | Response validation, provider identity, BTC fallback, FastNEAR account matching and RPC fallback, USD quotes and comparison timestamps |

### Saved menus and selections

Use an isolated profile and synthetic entries with external traffic blocked.

1. Open **w**. Move a wallet with **Shift+↑** and **Shift+↓**. Check that the highlight follows it, stops at the list boundaries and preserves group membership. Repeat in a filtered menu.
2. Open a wallet with **Enter**. Highlight another wallet and cancel. Reopen the terminal and verify that it restores the opened wallet and the saved order.
3. Open **g** and move a group. Confirm that the Wallets order stays unchanged. Rename the moved group and verify its position after a restart. Check that only empty groups and wallets can be deleted.
4. Check single and grouped EVM and NEAR rows. Switch members with **←/→**, then restart. Check that each selection survives USD reordering. Deleting one NEAR address must preserve the others.
5. Check [profile migrations](STORAGE.md#current-terminal-profile) through version 13 and failed writes. Verify that failed menu changes leave the saved order and active wallet intact.

Passing offline fixtures does not establish endpoint availability or mainnet correctness.

## Experimental browser vault checks

Verify that Dosis loads offline, including in profiles with an old font preference. On a LAN HTTP origin, verify that creation and import work without a persistence prompt and display the HTTP warning.

Run `just browser-check` for offline worker fixtures, storage migration, source references and onboarding. Use a disposable origin with outgoing provider traffic blocked. Block IndexedDB and verify that creation and import remain disabled. Restore IndexedDB access and reload. Check that a short password and mismatched passwords show a red alert distinct from general notices in light and dark mode. Generate a disposable phrase, reject a mismatched backup, verify the backup and reload. Check that only ciphertext and public metadata persist. Test wrong passwords, cancellation during unlock, inactivity, reveal, offline derivation, provider denial and deletion. Repeat import in a clean profile and compare receiving addresses. Never record words or passwords.

Check grid numbering and masking at 320–1280 px, paste lengths, keyboard movement, incorrect confirmation and reveal. Check that typed and pasted unknown words show ! in the theme loss color and block submission. Correct them to see ✓ in the gain color, then clear the fields to reset both marks. Check masked and visible entries in both modes. Import with requests intercepted. Verify 51 preview rows, no traffic before approval, skip and cancellation leaving an empty wallet, blocked providers returning unknown and one simulated funded result saving only on confirmation. Confirm price lookup never repeats the balance check. Reload and check that discovery stays closed.

## Browser watch-only checks

Run `just browser-check` to test the bundled WebAssembly with synthetic responses, verify the script policy, simulate denied IndexedDB access and stale writes, and render the Svelte onboarding form and network picker. The storage test uses an in-memory double. WASM tests cover legacy labels, invalid names, group collisions, multi-network deletion, sub-cent values, exact wallet totals, menu migration, grouped sorting, refresh concurrency, comparison failures and linked NEAR names.

For interactive checks use `just browser` with a disposable browser profile and block external traffic. Check narrow and desktop layouts, both modes of every theme and keyboard navigation. Toggle the sun or moon button twice with the dropdown closed. Verify the theme stays selected and the original mode returns. Open Create, Import and Watch from Home, then close each. On desktop, the artwork panel slides fully off the left edge and returns on Home. Where positions differ, the logo and header controls should glide both ways. Reverse mid-animation and check for jumps. Paused and reduced motion should switch layouts immediately. Verify the theme button keeps its width and every desktop label fits on one line. Compare the palette list with the [theme sheet](../brand/Themes.svg). On desktop, compare the [full-name logo](../brand/Wordmarks.svg), wallet leather and clasp with the selected theme in both modes. Check that the compact signature fits on narrow screens and matches the desktop flame and lettering in both modes of every theme. Check that the flame remains visible through a full animation loop. Hover over the wallet, move onto a raised card, then leave the artwork. Both cards should fan out, stay raised over the card and ease back into the wallet on exit. Check that pausing or enabling reduced motion disables the hover movement. Move the mouse across the welcome screen. Verify the flame trail matches the selected theme, fades when idle and lets clicks through. Click open space to check for a large spark burst. Hover over an enabled button and move between its icon and label. The glow and flames should persist until the pointer leaves. Clicking the button should neither restart the flames nor emit sparks. On creation and import, verify that theme and mode changes animate outward from their buttons without losing the form. Open Help from the footer. Hover over the circular Close button. The × spins continuously until the pointer leaves, unless reduced motion is enabled. Esc closes Help or the theme menu first. A second Esc leaves setup. Check the trail and button flames on both screens. Moving over a text input must not start a trail. Focus a text field to light its top edge. Check the same thin accent outline on seed words, passwords, names, search and watch addresses in both modes. Typing, deleting and pasting should briefly intensify the flames. Verify that blur clears them, button hover works independently and paused or reduced motion disables both effects. Seed screens must not emit click sparks. Other seed actions, touch, reduced motion and paused artwork produce no trail or bursts. Watch the background threads drift right through a 24-second loop without a jump or a gap at either edge. Pause the wallet and threads together, change the theme, and resume from the same position. With reduced motion enabled, verify that the illustration stays still and the pause button is hidden. Check that the dropdown opens below the palette button and leaves the page interactive. Click Help in the footer while the dropdown is open and confirm the same click closes the dropdown and opens Help. Click a theme and check that focus returns to the palette button. In browsers with view transitions, check that theme and mode changes spread from the button to the farthest corner over 0.6 seconds. Switch rapidly and verify that the last choice wins. With reduced motion or without view transitions, check that colors switch instantly. Press **t**, move with **↑/↓**, change modes with **←/→**, close with **Esc** and verify the theme and mode survive reload. Verify that blocked localStorage shows a warning without changing the wallet. The bundle tests check legacy preferences and local icon references. Review a synthetic address and confirm no requests before **Save and fetch**. Block the requests, verify the account remains saved and confirm reload attempts only the active wallet. Switch to an empty wallet and verify no requests on reload. Verify that opening an implicit NEAR holding never starts a name lookup until confirmation. Try duplicate entry, search, masking, clipboard denial, refresh with blocked traffic and removal cancellation. Switch groups and wallets. Rename a group, reload and confirm its wallets and cached readings survive. Check that deleting one shared EVM account leaves other wallets intact. Deny site storage in a fresh profile and confirm that editing the form cannot dismiss the warning or enable saving.

## Live provider checks

For an explicitly requested Cake Wallet node check, run `cargo test --locked -p mnyawa-chains live_monero_node -- --ignored --nocapture`. This checks mainnet synchronization, the latest blocks, genesis and a historical RingCT batch. It uses public heights without opening a wallet.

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

## Offline terminal recovery

The wallet export test uses an encrypted synthetic fixture and checks the highlighted wallet, watch-only rejection, wrong password, masked and visible grids, copy confirmation, cancellation and relocking. Clipboard tests check all five phrase lengths and write failure using memory buffers. Never capture a visible phrase in test output.

Run `just check`. The [derivation tests](../crates/chains/src/recovery.rs) generate synthetic inputs at all five lengths, reject invalid checksums, validate each candidate and check known Bitcoin and Ethereum addresses. They compare all five TON and Starknet templates at indices 0 and 1 with independent SDK vectors, check contract selection before unlock and reopen a temporary profile with funded and manually added contracts. They verify proof signatures, challenge binding and incorrect path rejection. The [terminal tests](../apps/tui/src/tui/mod.rs) cover masked grid entry, invalid word highlighting and correction across all themes, Space and Backspace across slots, multiline paste, overflow, password mismatch, the index-0 preview at three terminal widths, provider navigation and cancellation at 50 × 21. The grid test renders all 30 networks at minimum size and checks each icon, spinner changes and completion. Simulated scans check the four-worker limit, queued and active states, multiple paths, NEAR name aggregation, partial failures and cancellation of queued requests. The [vault test](../crates/wallet/src/watch/vault.rs) uses temporary files and simulated positive, failed and zero lookups. It checks incomplete imports, duplicates, rollback, legacy origin migration, reopen, password reuse across groups, rejection of a different password, automatic price requests scoped to the imported wallet, shared quote caching, deletion of the first wallet and ciphertext tampering. Never use production phrases or real profiles.
