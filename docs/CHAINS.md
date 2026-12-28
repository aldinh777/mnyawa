# Chain support roadmap

[Home](../README.md) · [Wallet flows](FLOWS.md) · [Acceptance tests](TESTING.md)

**Terminal watch-only status.** 30 targets have experimental public address adapters. The [terminal selector](../apps/tui/src/main.rs) excludes Monero because it lacks a public address balance lookup. The [offline fixtures](../crates/chains/src/fixtures.rs) exercise each enabled adapter with synthetic data. See the provider audit below for observed coverage. No sending, token discovery or transaction history support is implied.

**Browser watch-only status.** The WASM build exposes the same 30 balance targets and 31 price targets. [Synthetic browser checks](../apps/browser/test.mjs) cover the registry, Bitcoin fallback, EVM chain checks, grouped EVM accounts and XMR quote scope. The browser account picker lists 30 watchable networks. Monero price lookup lives in **Help**. Live browser compatibility remains unverified. Native availability does not establish cross-origin access. A blocked request can use only a listed backup, with no proxy.

The [network registry](../crates/chains/src/lib.rs) records the provider, asset, precision and price identifier for each target. The [lookup implementation](../crates/chains/src/provider.rs) defines request methods and response checks.

- [Monero](https://www.getmonero.org/resources/user-guides/view_only.html) requires additional private information for a view-only wallet. Never enter it here. [Zcash](https://zecblock.com/docs) supports transparent t-addresses only.
- Bitcoin and [Bitcoin Blake2b](https://bitcoin-blake.github.io/awesome-bitcoin-blake/) share address formats. Choose the correct network. XBT uses [Kilombino](https://mempool.kilombino.com/docs/api/rest) then [mempool.guide](https://mempool.guide/docs/api/rest) for balance and USD quotes. BTC uses [mempool.space](https://mempool.space/docs/api/rest) then [Blockstream Esplora](https://github.com/Blockstream/esplora/blob/master/API.md) for balances. BTC and Bitcoin Blake2b never share price or balance providers.
- Hyperliquid covers spot HYPE. HyperEVM covers native HYPE. DOT uses Asset Hub free balance, TAO uses free balance and NEAR uses the liquid account amount. Staking positions are outside this view.
- Cardano accepts one mainnet base or enterprise payment address. ICP accepts a ledger account ID, XRP a classic address and TON a friendly mainnet address. Stellar accepts G accounts. Sui and Starknet accept full-length hexadecimal addresses.
- The original list below preserves the requested labels. The terminal uses OKB for [X Layer](https://www.okx.com/web3/explorer/xlayer), BNB Smart Chain for BNB, Avalanche C-Chain for AVAX, Arbitrum One for Arbitrum and Polygon PoS for POL.

## Provider checks and fallback

The terminal discloses the ordered endpoints before lookup. Eighteen networks have a second balance endpoint in the [registry](../crates/chains/src/lib.rs). A confirmed zero ends the lookup. An invalid address, a chain ID mismatch or an out-of-range balance stops it. Each EVM endpoint must pass its own chain ID check before receiving an address.

All assets except Bitcoin Blake2b use [DefiLlama](https://github.com/DefiLlama/api-docs/blob/main/llms-free.txt) by asset ID first. BTC and XMR can fall back to the latest USD trade from Kraken. The remaining DefiLlama assets can fall back to [CoinGecko](https://docs.coingecko.com/reference/simple-price). Require a positive quote with a source timestamp no older than one hour. Never substitute Kraken’s XBT market for Bitcoin Blake2b.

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
| Near              | NEAR |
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
| Smart contract | TON, Starknet | Watch a known contract address. Recovery may also require the wallet version or deployment parameters. |

Hyperliquid spot and Injective can share an identity with an EVM account. Keep their native lookups separate. For example, [Hyperliquid spot and HyperEVM](https://hyperliquid.gitbook.io/hyperliquid-docs/for-developers/hyperevm/hypercore-less-than-greater-than-hyperevm-transfers) hold separate HYPE balances even when the address matches.

### Address discovery and recovery

Bitcoin’s four common single-key formats are legacy, nested SegWit, native SegWit and Taproot. Receiving and change are address roles within a format. Verify Bitcoin Blake2b derivation paths independently. Matching address prefixes alone cannot establish compatibility.

For Bitcoin recovery, [BIP44](https://bips.dev/44/) stops external address discovery after 20 consecutive unused addresses. A batch of 16 is a possible request size, independent of that stopping rule. A previously used address with zero balance still counts as used. Include change when totaling unspent outputs. Treat failed lookups as unknown and mark incomplete totals. [Kaspa](https://kaspa.aspectron.org/wallets/primitives/derivations.html) and [Cardano](https://cips.cardano.org/cip/CIP-1852) also distinguish receiving and change branches. Check their recovery rules separately.

[Monero view-only recovery](https://www.getmonero.org/resources/user-guides/view_only.html) needs a private view key and public spend key. Scanning from a suitable restore height finds incoming payments. Without up-to-date key images, spent outputs can inflate the balance. [Shielded Zcash](https://zcash.github.io/librustzcash/rustdoc/latest/zcash_client_backend/data_api/index.html) has its own scanning rules. Both clients support transparent Zcash addresses. Only the browser offers Monero price quotes in the UI.

Discovery is a proposal. Keep it separate from refreshing known balances and importing transactions. Never start it during onboarding, sync or background refresh. Any future discovery action must explain which addresses providers could link and require explicit user consent. Keep private viewing material local.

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
