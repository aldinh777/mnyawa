# Chain support roadmap

[Home](../README.md) · [Wallet flows](FLOWS.md) · [Acceptance tests](TESTING.md)

**Terminal watch-only status.** 30 targets have experimental public address adapters. The [watch-only selector](../apps/tui/src/main.rs) excludes Monero. A [new terminal seed wallet](FLOWS.md#terminal-seed-creation) starts empty. An [imported wallet](FLOWS.md#terminal-bip39-import) can also start empty without a scan. [Offline tests](../apps/tui/src/tui/recovery.rs) reach Monero restore height selection before any funded address or network request. Saved BIP39 wallets have a separate [manual Monero scan](#monero-mainnet). The [offline fixtures](../crates/chains/src/fixtures.rs) exercise each enabled adapter with synthetic data. See the provider audit below for observed coverage. No sending, token discovery or transaction history support is implied.

**Experimental browser derivation.** [Worker checks](../apps/browser/seed-test.mjs) exercise the shared next receiving path on all 30 watchable networks, including every supported TON and Starknet template. TON V4R1 indices 0 and 1 match the native fixtures. Address validation alone cannot establish ownership or deployment. The import worker also validates 51 index-0 addresses across the same 30 networks. [Offline scan checks](../apps/browser/test.mjs) exercise cancellation, partial failures, duplicate exclusion and quote reuse. Browser import scans require explicit confirmation and exclude Monero. The browser cannot sign. Live compatibility remains unverified.

**Browser watch-only status.** The WASM build exposes the same 30 balance targets and 31 price targets. [Synthetic browser checks](../apps/browser/test.mjs) cover the registry, Bitcoin fallback, EVM chain checks, grouped EVM and NEAR accounts, explicit FastNEAR name verification, 24-hour quotes and XMR quote scope. The browser account picker lists 30 watchable networks. Saved Monero accounts refresh the XMR price without starting a scan. Live browser compatibility remains unverified. Native availability does not establish cross-origin access. A blocked request can use only a listed backup, with no proxy.

The [offline browser fixtures](../apps/browser/seed-test.mjs) check address QR generation for the 30 watchable networks and the Monero primary address. The browser bundles [logos for all 31 networks](../brand/svg/network-icons.svg) by network ID. The [bundle checks](../apps/browser/test.mjs) compare the icon set to the registry. For saved Monero accounts, **Network providers** lists the [manual scan](FLOWS.md#browser-monero-scan) node separately from the price providers.

The [network registry](../crates/chains/src/lib.rs) records the provider, asset, precision and price identifier for each target. The [lookup implementation](../crates/chains/src/provider.rs) defines request methods and response checks.

- [Monero](https://www.getmonero.org/resources/user-guides/view_only.html) requires additional private information for a view-only wallet. Never enter it here. [Zcash](https://zecblock.com/docs) supports transparent t-addresses only.
- Bitcoin and [Bitcoin Blake2b](https://bitcoin-blake.github.io/awesome-bitcoin-blake/) share address formats. Choose the correct network. XBT uses [Kilombino](https://mempool.kilombino.com/docs/api/rest) then [mempool.guide](https://mempool.guide/docs/api/rest) for balances. USD quotes use [xbt.live](https://xbt.live/developers/) then Kilombino. The terminal compares the current quote with the closest USD point from the same provider 24 hours earlier, within 30 minutes. For xbt.live it uses the wallet feed and the price series in milliseconds. Offline fixtures check the series identity, currency, time window and fallback. BTC uses [Cake Wallet](https://mempool.cakewallet.com/docs/api/rest) then [Emzy](https://mempool.emzy.de/docs/api/rest) for balances. BTC and Bitcoin Blake2b never share price or balance providers.
- NEAR uses [FastNEAR](https://github.com/fastnear/fastnear-api-server-rs) at `api.fastnear.com/v1/account/{account_id}/full`. Both clients check the returned account ID and use only `state.balance` in yoctoNEAR. This liquid balance excludes locked amounts, tokens and staking positions. A failed lookup falls back to the finalized `view_account` query on `free.rpc.fastnear.com`. Offline tests cover confirmed zero, large amounts, missing state, account mismatch and fallback.
- Hyperliquid uses spot HYPE for its native row. HyperEVM covers native HYPE. DOT uses Asset Hub free balance, TAO uses free balance and NEAR uses the liquid account amount. The terminal and browser show staking separately.
- Cardano accepts one mainnet base or enterprise payment address. ICP accepts a ledger account ID, XRP a classic address and TON a friendly mainnet address. Stellar accepts G accounts. Sui and Starknet accept full-length hexadecimal addresses.
- The original list below preserves the requested labels. The terminal uses OKB for [X Layer](https://www.okx.com/web3/explorer/xlayer), BNB Smart Chain for BNB, Avalanche C-Chain for AVAX, Arbitrum One for Arbitrum and Polygon PoS for POL.

## Hyperliquid Spot and Earn

The browser and terminal [adapter and offline fixtures](../crates/chains/src/provider/hyperliquid.rs) reuse the [HyperCore spot snapshot](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/info-endpoint/spot) for positive token totals including amounts on hold. Spot HYPE stays on the parent. The [info endpoint](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/api/info-endpoint) at `api.hyperliquid.xyz/info` also receives the public address for `borrowLendUserState`. Earn uses positive `supply.value` amounts, including accrued interest and supplied collateral. The wallet ignores borrow amounts, outcome contracts, vaults and perps. Totals are gross holdings.

For [portfolio margin](https://hyperliquid.gitbook.io/hyperliquid-docs/trading/portfolio-margin), both clients assume supply is already included when the spot response explicitly reports a positive supplied amount covered by the spot total. It marks that Earn row **Included** and omits it from the sum. Other Earn rows count separately.

The address-free `spotMetaAndAssetCtxs` and `allBorrowLendReserveStates` requests supply symbols, direct USDC mark prices, previous-day prices and fallback reserve oracle prices. USDC quotes estimate USD at parity. For HyperCore USDC (index 0) with an exact $1 current quote and no previous-day quote, the 24-hour comparison also uses $1. This assumption applies only to the quote currency. Token indices identify assets even when symbols match. Missing symbols use the index with a T prefix. Both clients keep cached Spot and Earn balances independently after failures. The browser flags a partial total if either lookup fails. Tests cover duplicate rows, missing quotes, margin overlap and mixed spot, supply and debt. Live coverage remains unverified.

## Native staking

The [read-only adapters](../crates/chains/src/provider/staking.rs) have [synthetic response tests](../crates/chains/src/provider/staking/tests.rs). Live staking compatibility remains unverified. The browser and terminal share these checks for saved accounts. [Offline browser tests](../apps/browser/test.mjs) cover all 17 provider routes, validator credentials, exact NEAR amounts, stale readings, HyperCore overlap and DOT totals. Import scans exclude stake. There is no staking, withdrawal or signing action.

| Automatic during interactive wallet refresh | Amount shown |
| --- | --- |
| Near Protocol | Sum of `get_account_staked_balance` across [FastNEAR pools](https://docs.fastnear.com/api/v1/account-full). The existing FastNEAR RPC receives the public account and pool IDs even when the liquid balance succeeds. |
| Solana | Delegations with the saved withdraw authority and no deactivation epoch. Includes activating stake. Excludes rent. Browser staking uses MoltNode with Pocket Network as backup. Public RPCs may restrict filtered program queries. |
| Sui | Principal of owned [StakedSui objects](https://docs.sui.io/operators/exchange-integration), including pending deposits. Excludes rewards. |
| Hyperliquid | HyperCore delegated HYPE, separate from spot and HyperEVM. |
| TRON | Own frozen TRX including resources delegated to others. |
| Injective | Bonded INJ delegation balances. |
| Cardano | Current ADA at the saved payment address when its stake credential is delegated. Already included in native balance. |
| Polkadot | Active self-controlled direct ledger on Asset Hub. Already included in free balance. Excludes nomination pools. |
| Bittensor | Root TAO plus subnet alpha at current on-chain spot prices. This estimate excludes trade impact. |
| BNB Smart Chain | [StakeHub validator credits](https://docs.bnbchain.org/bnb-smart-chain/staking/developer-guide/) valued with getPooledBNB via Multicall3. |
| Monad | Active stake from the [staking precompile](https://monad.docsbot.app/reference/staking/api). |

Incomplete responses fail the staking refresh. Limits include 16 NEAR pools, 16 Monad delegations, 16 Bittensor networks, 50 Sui objects, 100 Injective delegations and 512 BNB validators. A failed staking query leaves any saved reading marked as cached.

| One confirmed link per account | Scope |
| --- | --- |
| Ethereum | Validator index at ethereum-beacon-api.publicnode.com. Active validator balance only when execution withdrawal credentials match the saved address. |
| Avalanche | P-Chain address at api.avax.network using [platform.getStake](https://build.avax.network/docs/rpcs/p-chain/staking/platform_getStake). |
| Polygon | Ethereum ValidatorShare contract at ethereum-rpc.publicnode.com. |
| Starknet | STRK pool contract with v1 member and parameter views. |
| TON | Standard [nominator pool](https://github.com/ton-blockchain/nominator-pool) active amount for a basechain account. |
| Internet Computer | Ledger balance of a manually identified neuron staking account. No neuron status or ownership verification. |

Verify each link independently. A linked contract can report misleading amounts. Avoid tracking the same stake as another account or token.

## Browser token balances

[Browser fixtures](../apps/browser/test.mjs) exercise the shared Rust token adapter through WASM for ERC-20 on registered EVM networks, NEP-141, SPL and ordinary Token-2022 balances. The same suite checks HyperCore position refresh, overlap, stale quotes and removal. They cover chain ID checks, full-width amounts, mint and program checks, unsupported extensions, missing prices, duplicates and saved readings. [Render tests](../apps/browser/render-test.ts) cover nested rows and grouped totals. Live provider and cross-origin compatibility remain unverified.

EVM tokens and terminal SPL lookups use the network’s balance providers. NEP-141 uses only `free.rpc.fastnear.com`. Browser SOL, SPL and staking requests use [MoltNode](https://moltnode.ag/solana) at `moltnode.ag/solana` with [Pocket Network](https://docs.pocket.network/developers/supported-chains/) at `solana.api.pocket.network` as backup. MoltNode lists QuickNode, PublicNode and Solana as upstream providers. Chromium checks from localhost with a synthetic address succeeded for SOL, mint, SPL owner and filtered stake and token requests through MoltNode. The indexed queries returned empty arrays. Terminal routing stays unchanged. DefiLlama receives the chain and contract or mint. Token icons use local initials and network badges.

Browser SPL retries blocked mint reads with `getMultipleAccounts` for the one mint. If the owner method is blocked, [getProgramAccounts](https://solana.com/docs/rpc/http/getprogramaccounts) filters by both mint and owner under the verified token program. Both routes validate the returned accounts before summing. HTTP 403 on the owner query also triggers the filtered method. A verified mint with an inaccessible owner balance can be saved with an unknown balance. Invalid mints and unsupported extensions still block saving. A failed lookup never becomes a zero balance. Offline fixtures cover denied methods and missing indexes. Two Chromium checks from localhost with a synthetic owner succeeded for SOL and mint reads. Pocket returned HTTP 200 with RPC error `-32010` for the stake and SPL program filters and the SPL owner lookup. Earlier owner queries succeeded, so indexed access is unreliable.

## Terminal token balances

The [token adapter](../crates/chains/src/provider/token.rs) supports manually entered [ERC-20](https://eips.ethereum.org/EIPS/eip-20) contracts on registered EVM networks, [NEP-141 contracts](https://docs.near.org/primitives/ft/ft) on Near Protocol and [Solana mints](https://solana.com/docs/tokens). Hyperliquid spot is separate from HyperEVM. The EVM adapter verifies the chain ID and reads decimals, balance and optional symbol with `eth_call`. The Solana adapter checks the initialized mint and program, then sums raw amounts from [getTokenAccountsByOwner](https://solana.com/docs/rpc/http/gettokenaccountsbyowner) filtered by mint at finalized commitment. Both the original Token Program and Token-2022 support ordinary balances. Scaled, interest-bearing and confidential balance extensions are unsupported. Both clients can save a verified mint when an owner query is unavailable. [Offline wallet tests](../crates/wallet/src/watch/tokens.rs) distinguish this missing reading from a confirmed zero after refresh.

NEAR uses finalized `ft_metadata` and `ft_balance_of` calls at `free.rpc.fastnear.com`. This provider receives the selected contract ID and public owner ID. The wallet reads the raw unsigned 128-bit amount and contract decimals on every refresh. No token discovery runs. Offline fixtures cover malformed IDs, maximum balances, decimal mismatches and owner privacy in price requests.

Token quotes use only DefiLlama by chain and contract or mint, never by ticker. A missing market leaves the balance visible. Symbols come from the contract, Token-2022 metadata, the matching price entry or a local label. No external metadata URLs are opened. Offline fixtures exercise chain mismatch, full-width amounts, symbol parsing, quote identity, both Solana programs, duplicate accounts, zero balances and mint mismatch. Live coverage remains unverified.

## Provider checks and fallback

The terminal discloses the ordered endpoints before lookup. Eighteen networks have a second balance endpoint in the [registry](../crates/chains/src/lib.rs). A confirmed zero ends the lookup. An invalid address, a chain ID mismatch or an out-of-range balance stops it. Each EVM endpoint must pass its own chain ID check before receiving an address.

All native assets except Bitcoin Blake2b use [DefiLlama](https://github.com/DefiLlama/api-docs/blob/main/llms-free.txt) by asset ID first. BTC and XMR can fall back to the latest USD trade from Kraken. The remaining DefiLlama assets can fall back to [CoinGecko](https://docs.coingecko.com/reference/simple-price). Require a positive quote with a source timestamp no older than one hour. Never substitute Kraken’s XBT market for Bitcoin Blake2b.

Across the 2026-12-28 [provider audit](TESTING.md) and its targeted retry, the terminal client received a usable balance for all 30 address-based targets and a USD quote for all 31 targets, including XMR. Shared quotes were requested once per asset.

- Bitcoin succeeded through mempool.space, Bitcoin Blake2b through Kilombino, Robinhood through PublicNode and Zcash through ZecBlock. Some backups timed out, failed TLS or returned rate limits.
- The full audit returned 26 balances. After switching to public fixtures, `just providers trx xrp xlm ada` returned balances and USD quotes for TRON, XRP, Stellar and Cardano. All providers in that retry passed. A missing account still counts as unknown.

## Portfolio targets

Track these coins together in one portfolio. The order follows the requested list and leaves implementation priority open. Each row preserves the requested name and ticker. Confirm the exact network and asset identifiers before implementing an adapter.

| Network           | Coin |
| ----------------- | ---- |
| Bitcoin           | BTC  |
| Monero            | XMR  |
| Ethereum          | ETH  |
| Bitcoin Blake2b   | XBT  |
| Solana            | SOL  |
| Zcash             | ZEC  |
| Sui               | SUI  |
| Near Protocol     | NEAR |
| Hyperliquid       | HYPE |
| HyperEVM          | HYPE |
| TRON              | TRX  |
| BNB Chain         | BNB  |
| Avalanche         | AVAX |
| Arbitrum          | ETH  |
| Optimism          | ETH  |
| Robinhood         | ETH  |
| Base              | ETH  |
| Polygon           | POL  |
| Monad             | MON  |
| XRP               | XRP  |
| Starknet          | STRK |
| Bittensor         | TAO  |
| Stellar           | XLM  |
| Kaspa             | KAS  |
| Cardano           | ADA  |
| TON               | GRAM |
| Injective         | INJ  |
| Polkadot          | DOT  |
| Internet Computer | ICP  |
| Dogecoin          | DOGE |
| X Layer           | OKX  |

Keep the five ETH balances separate by network. Likewise, track HYPE on Hyperliquid and HyperEVM separately. Never use a ticker alone to identify an asset.

## Account types

In the [wallet structure](../README.md#wallet-structure), the wallet source determines what information is available. The account type describes how addresses relate to holdings. The balance lookup method depends on both. For example, a single Bitcoin address lets you watch that address alone, even if it came from a wallet with thousands of addresses.

The [terminal tests](../apps/tui/src/tui/mod.rs) verify that Ethereum and Base entries with the same address share an account within a wallet and refresh in separate network rows. They also verify that **r** and **R** includes both networks and excludes entries in other wallets and groups using offline fixtures. The [provider fixtures](../crates/chains/src/fixtures.rs) check whether Bitcoin used its balance backup and whether price lookups attempted the alternate provider after primary failure. The same fixtures exercise 24-hour market quotes from DefiLlama historical prices, Kraken five-minute candles, CoinGecko market charts and Bitcoin Blake2b historical prices. These routes have only been checked with synthetic data. Missing historical coverage leaves the current quote usable. HD networks still track one public address per entry. [Offline valuation tests](../crates/chains/src/fixtures.rs) cover zero, sub-cent balances and full-precision amounts below the terminal display threshold.

These five types describe the planned design across all 31 targets. They can overlap. An EVM account can also come from a hierarchical deterministic (HD) wallet.

| Account type | Portfolio targets | How to track holdings |
| --- | --- | --- |
| HD with multiple addresses | Bitcoin, Bitcoin Blake2b, Dogecoin, Kaspa, Cardano, transparent Zcash | Combine holdings across known receiving and change addresses. Follow each wallet’s derivation rules. |
| Shared EVM address | Ethereum, BNB Smart Chain, Avalanche C-Chain, Arbitrum, Optimism, Robinhood, Base, Polygon, Monad, HyperEVM, X Layer | A single externally owned address can span networks. Query each selected network separately. |
| Persistent account | Solana, Sui, NEAR, TRON, XRP, Bittensor, Stellar, Polkadot, Internet Computer, Hyperliquid, Injective | Look up a known account. Check the scope of each result, such as liquid funds, token accounts or subaccounts. |
| Privacy | Monero, shielded Zcash | Scan for payments using network-specific viewing information. A public address alone cannot reveal the balance. |
| Smart contract | TON, Starknet | Watch a known address or derive one of the supported terminal BIP39 contract templates. |

Hyperliquid spot and Injective can share an identity with an EVM account. Keep their native lookups separate. For example, [Hyperliquid spot and HyperEVM](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/hyperevm/hypercore-less-than-greater-than-hyperevm-transfers) hold separate HYPE balances even when the address matches.

### Address discovery and recovery

Bitcoin’s four common single-key formats are legacy, nested SegWit, native SegWit and Taproot. Receiving and change are address roles within a format. Verify Bitcoin Blake2b derivation paths independently. Matching address prefixes alone cannot establish compatibility.

For Bitcoin recovery, [BIP44](https://bips.dev/44/) stops external address discovery after 20 consecutive unused addresses. A batch of 16 is a possible request size, independent of that stopping rule. A previously used address with zero balance still counts as used. Include change when totaling unspent outputs. Treat failed lookups as unknown and mark incomplete totals. [Kaspa](https://kaspa.aspectron.org/wallets/primitives/derivations.html) and [Cardano](https://cips.cardano.org/cip/CIP-1852) also distinguish receiving and change branches. Check their recovery rules separately.

[Monero view-only recovery](https://www.getmonero.org/resources/user-guides/view_only.html) needs a private view key and public spend key. Scanning from a suitable restore height finds incoming payments. Without up-to-date key images, spent outputs can inflate the balance. [Shielded Zcash](https://zcash.github.io/librustzcash/rustdoc/latest/zcash_client_backend/data_api/index.html) has its own scanning rules. Both clients support transparent Zcash addresses. Both clients support Monero price quotes.

History discovery remains disabled. The [terminal import](FLOWS.md#terminal-bip39-import) offers a separate, explicitly confirmed balance check. No scan starts when entering words, opening a profile or syncing.

### Monero mainnet

The [shared scanner](../crates/chains/src/monero/mod.rs) follows [Cake Wallet’s BIP39 conversion](https://github.com/cake-tech/cake_wallet/blob/main/cw_monero/lib/bip39_seed.dart). It derives BIP32 path `m/44'/128'/0'/0/0` with an empty passphrase, reduces the child bytes as a little-endian spend scalar and derives the private view key with Keccak-256 and scalar reduction. The scan consumes Monero keys independently of the seed format.

The only block source is [Cake Wallet’s default node](https://github.com/cake-tech/cake_wallet/blob/main/assets/node_list.yml), `https://xmr-node.cakewallet.com:18081`. The [adapter](../crates/chains/src/monero/node.rs) checks mainnet sync with `/get_info` and requests contiguous batches using `/getblocks.bin`. It checks block heights, links, transaction hashes and the reported tip. Cake Wallet returned zero prunable hashes and omitted the binary tip hash. The adapter requests full transactions and checks the final hash against a fresh `/get_info` response. This requires more bandwidth. The node remains trusted for chain selection and completeness. The client does not validate proof of work or consensus.

The [browser scanner](../crates/chains/src/monero/browser.rs) processes one batch at a time in a dedicated worker. Requests start at 32 blocks and adapt between 1 and 120. The worker limits info responses to 64 KiB and binary responses to 16 MiB. Oversized batches retry at half the count until one block remains. [Offline worker tests](../apps/browser/seed-test.mjs) check genesis, checkpoint authentication, interruption and tip verification. A Chromium reachability check covered preflight and POST for both endpoints with a single block. A full live browser scan remains unverified.

In the terminal, one downloader reserves a slot before each request. The [scan pipeline](../crates/chains/src/monero/pipeline.rs) holds at most four batches across downloading, scanning and merging. Requests start at 120 blocks and adjust between 20 and 1,000, capped by the remaining height. A public request for 1,001 blocks from height 1 returned 1,000. If a response exceeds 128 MiB, the downloader retries from the same height with half the requested count, down to 20. The reduced count becomes the ceiling for that download stream. An oversized response at or below 20 stops the scan.

After each successful download except the first, the scanner counts occupied slots, including the batch just received. One occupied slot halves the next request. Four double it. Two or three leave it unchanged. The first download always leaves three idle slots, so it does not trigger a reduction. Short responses advance by the number of blocks returned.

Sixteen terminal workers share a queue of blocks in chain order. Idle workers can start the next batch while earlier blocks are still running. A single coordinator checks parent links and applies receipts and spends in block order. Only the last merge in a batch releases its slot. On a rewind, the scanner stops the pool and discards unmerged results before starting a fresh queue. The [scan monitor](../crates/chains/src/monero/monitor.rs) tracks request ranges, response byte counts, assigned blocks and pending work in memory.

The scanner reads version 1 amounts and decrypts RingCT outputs locally. It matches input key images, counts a repeated output key once and sums confirmed unspent amounts in integer atomic units (12 decimals). [Offline tests](../crates/chains/src/monero/tests.rs) cover an independently computed address, legacy receipts, RingCT change, spending and chain replacement. The [genesis fixture](https://monero-book.cuprate.org/consensus_rules/genesis_block.html) checks the mainnet block hash. On 2026-12-29 the live adapter verified 256 blocks starting at height 0, 256 starting at 1,600,000 and three ending at 3,838,315. Full-chain performance and live wallet balances remain unverified.

### Terminal BIP39 paths

The [native adapter](../crates/chains/src/recovery.rs) checks 51 network and address pairs on 30 networks. It uses English [BIP39](https://bips.dev/39/) with an empty passphrase. These are selected wallet conventions. Different paths, higher indices, token-only balances, staking, spent addresses, shielded funds and unsupported wallets can be missed. A zero result cannot establish that an address was never used.

New imports check only index 0 on each path. Previously saved addresses at higher indices remain available. Manual additions use the first unsaved receiving index on the selected network. BTC and XBT use native SegWit. Substrate uses the root followed by `//0`, `//1` and so on.

A confirmed seed discovery scan, adding an implicit NEAR address in the TUI or confirming **n** on a saved implicit address sends the NEAR public key to [FastNEAR](https://github.com/fastnear/fastnear-api-server-rs) at `api.fastnear.com/v0/public_key/{key}`. The [name lookup](../crates/chains/src/near.rs) checks up to eight unique named accounts at finality through `free.rpc.fastnear.com`. Only [full access keys](https://docs.auth.near.org/home/guides/sign-messages) qualify for native balance checks. A missing lookup or failed verification makes name coverage incomplete. Saved names are watch-only because key permissions may change.

- Bitcoin and XBT each check four formats on two branches, giving 16 checks combined.
- DOGE, ZEC, KAS and ADA each check receiving and change, giving 8 checks combined.
- TON checks two contract templates and Starknet checks three, giving 5 checks combined.
- The other 22 networks each check one address, giving 22 checks combined.

In the table, `i` is 0 and `r` covers 0 for receiving and 1 for change. See [registered coin types](https://github.com/satoshilabs/slips/blob/master/slip-0044.md). Secp256k1 keys use BIP32.

| Network | Selected path and address |
| --- | --- |
| Bitcoin | `m/p'/0'/0'/r/i` for purposes 44, 49, [84](https://bips.dev/84/) and [86](https://bips.dev/86/). P2PKH, nested SegWit, native SegWit and Taproot |
| Bitcoin Blake2b | Check the same BTC addresses separately on XBT for shared holdings. [Fork wallets](https://bitcoin-blake.github.io/awesome-bitcoin-blake/) may use other paths. No independent XBT path assumed. |
| Ethereum, BNB Smart Chain, Avalanche C-Chain, Arbitrum One, Optimism, Robinhood, Base, Polygon PoS, Monad, HyperEVM, X Layer, Hyperliquid spot and Injective | `m/44'/60'/0'/0/i`. Last 20 bytes of Keccak-256 of the uncompressed public key without prefix. Injective encodes these bytes as Bech32 with prefix `inj`. |
| Dogecoin, transparent Zcash, [Kaspa](https://kaspa.aspectron.org/wallets/primitives/derivations.html) | `m/44'/c'/0'/r/i`. Coin 3 for DOGE and 133 for ZEC use P2PKH. Coin 111111 uses the Kaspa x-only address. |
| TRON, Internet Computer | `m/44'/c'/0'/0/i`. Coin 195 uses TRON Base58Check. Coin 223 uses a secp256k1 self-authenticating principal and default ledger subaccount. |
| XRP | `m/44'/144'/i'/0/0` classic secp256k1 account |
| Solana, [Sui](https://docs.sui.io/develop/transactions/transaction-auth/auth-overview), [NEAR](https://github.com/near/near-slip10), [Stellar](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0005.md) | [SLIP-0010](https://github.com/satoshilabs/slips/blob/master/slip-0010.md) Ed25519. Respectively `m/44'/501'/i'/0'`, `m/44'/784'/i'/0'/0'`, `m/44'/397'/i'` for implicit accounts and `m/44'/148'/i'` for G accounts. |
| Cardano | [Icarus](https://cips.cardano.org/cip/CIP-0003/annex/Icarus) root, [CIP-1852](https://cips.cardano.org/cips/cip1852) base addresses with `m/1852'/1815'/0'/r/i` and stake role 2, index 0 |
| Polkadot and Bittensor | Substrate BIP39 entropy with sr25519. Root only, SS58 prefix 0 or 42 respectively. |

The initial import skips Monero. Saved wallets can scan Monero separately.

### TON and Starknet contract addresses

The terminal checks all five [contract templates](../crates/chains/src/recovery/contracts.rs) at index 0 after confirmation. For manual additions it finds the first unsaved address for the selected template. Verify each address against the source wallet. A different class, wallet ID, salt, guardian, derivation path or constructor can produce another address.

- [TON BIP39](https://docs.ton.org/contracts/standard/wallets/mnemonics) uses Ed25519 SLIP-0010 at `m/44'/607'/i'`. The [V4R1](https://github.com/toncenter/tonweb/blob/master/src/contract/wallet/WalletContractV4.js) wallet ID is 698983191. [W5 (V5R1)](https://docs.ton.org/contracts/standard/wallets/v5) uses mainnet global ID −239 and subwallet 0. Both use workchain 0 and non-bounceable friendly addresses. Native TON mnemonic conversion is unsupported.
- Starknet uses BIP32 at `m/44'/9004'/0'/0/i` and [Stark key grinding](https://github.com/paulmillr/scure-starknet). The owner public key doubles as the salt. The deployer is zero. The [Starkli templates](https://github.com/xJonathanLEI/starkli/blob/master/src/account.rs) pin OpenZeppelin 1.0.0 with `[owner]`, Argent X 5.16.3 with `[0, owner, 1]` (no guardian), and the [Braavos 3.37.4 base class](https://github.com/xJonathanLEI/starkli/blob/master/src/subcommands/account/braavos/init.rs) with `[owner]`. These identify individual deployment configurations. Other versions and multisig deployments can be missed.

Offline vectors at indices 0 and 1 match TON Core, TonWeb V4R1 code, the TON SDK W5 implementation and Starknet.js with the same deployment parameters. No contract is deployed by the wallet.

**Evidence, 2026-12-29.** An offline import fixture verifies that Ethereum and Base share a USD quote, a failed Solana quote preserves the scanned balance and other wallets stay unchanged. Offline tests check the 51 index-0 candidates and validate every generated address with its adapter, compare selected BTC and ETH vectors and verify signatures for each key family. Offline fixtures cover BTC fallback and NEAR key identity, permissions and positive name filtering. Independent wallet interoperability for other paths and live scan coverage remain unverified.

## Implementation notes

These examples cover selected targets. Confirm network variants such as Avalanche C-Chain before adopting them. Treat test networks such as Ethereum Sepolia as separate environments and exclude them from mainnet holdings.

| Network                                                                     | Example acceptance case                                                                                                                                               |
| --------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [Ethereum Sepolia](https://ethereum.org/en/developers/docs/networks/)       | Import a watched address, ETH payment and ERC-20 receipt. Rehearse a send with test assets only.                                                                      |
| Ethereum                                                                    | ETH and ERC-20 balances, receive, manual hash import and fee accounting. Gate sending separately.                                                                     |
| BNB Smart Chain                                                             | Distinguish BNB from tokens and identical contract addresses on other networks.                                                                                       |
| [Polygon PoS](https://docs.polygon.technology/pos/reference/rpc-endpoints/) | Check fee currency, POL display and legacy symbol metadata.                                                                                                           |
| Avalanche C-Chain                                                           | Reject addresses and transaction identifiers for other Avalanche chains.                                                                                              |
| [Base](https://docs.base.org/get-started/connect-to-base), OP Mainnet       | Verify execution, data and applicable operator charges separately per network and upgrade. See [OP fee components](https://docs.optimism.io/stack/transactions/fees). |
| Arbitrum One                                                                | Confirm which receipt values already include data costs. Test against a known total before enabling fee display.                                                      |
| Hyperliquid, HyperEVM, Monad                                                | Check which Hyperliquid balances to include alongside HyperEVM without double counting. Identify transfers requiring traces on Monad.                                 |

## Protocol considerations

| Network    | Required investigation                                                                                                                                             |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Bitcoin    | Multiple inputs and outputs, change ownership, UTXO locking, replacement and fee attribution                                                                       |
| Solana     | Signatures, inner instructions, token accounts, fee payer and failed transactions                                                                                  |
| TRON       | TRX, TRC-20, receipts, resource usage and actual amounts charged                                                                                                   |
| TON        | Address forms, contract versions and multi-message transactions                                                                                                    |
| XRP Ledger | Destination tags, delivered amounts and reserve-aware spending                                                                                                     |
| Sui        | Verify asset identity and gas accounting                                                                                                                           |
| Monero     | Separate privacy and recovery design. A public hash alone cannot establish wallet ownership or amounts. Defer until the user approves a compatible local workflow. |

No chain inherits support from the previous project. A custom RPC entry changes the endpoint for a known network. It cannot enable an unknown chain or grant signing capabilities.

## Capability gates

Track each combination of network, platform and capability independently. Suggested states are **proposed**, **fixture-tested**, **testnet-tested**, **verified** and **disabled**. A chain can be read-only. Keep unsupported buttons disabled with an explanation.

| Capability        | Required evidence before marking verified                                                                            |
| ----------------- | -------------------------------------------------------------------------------------------------------------------- |
| Watch and receive | Network identity, address validation, QR round trip and any memo or tag requirements                                 |
| Balance           | Native and token amounts, decimal bounds, zero versus failed lookup, stale timestamp                                 |
| Hash import       | Valid and malformed IDs, wrong network, unrelated account, pending, failed, duplicate and multiple-transfer fixtures |
| Fee display       | Actual asset, exact amount, payer or unknown, incomplete receipt, sponsored and zero cases where applicable          |
| Send              | Reviewed fields match signed bytes, wrong-network rejection, test-network broadcast and uncertain outcome recovery   |

For each proposed addition record the authoritative network reference, ID, supported asset types, finality policy, fee rules, RPC methods, endpoint privacy, browser compatibility, known gaps, fixture paths, tested client versions and verification date. Verify against the selected network before enabling it. A generic EVM response is insufficient evidence for network-specific fees.

When disabling a network, retain local history, asset identity and export capability. Never silently map a retired ID to another network.
