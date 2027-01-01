//! Watch-only native assets and manually selected tokens. Never infer network identity from a ticker.
mod address;
pub const MONERO_NODE: &str = "https://xmr-node.cakewallet.com:18081";
pub const MONERO_PATH: &str = "m/44'/128'/0'/0/0";
const FASTNEAR_API: &str = "api.fastnear.com";
pub const FASTNEAR_RPC: &str = "free.rpc.fastnear.com";
mod market;
pub use market::MarketChange;
mod provider;
use Kind::*;
pub use num_bigint::BigUint;
#[cfg(not(target_arch = "wasm32"))]
pub use provider::Client;
pub use provider::hyperliquid;
pub use provider::token;
pub use provider::{BaseUnits, Lookup, Quote, total_usd, usd_balance, usd_order, valuation};

#[derive(Clone, Copy)]
enum Kind {
    Bitcoin,
    Private,
    Evm(u64),
    Blake,
    Solana,
    Zcash,
    Sui,
    Near,
    Spot,
    Tron,
    Xrp,
    Stark,
    Tao,
    Stellar,
    Kaspa,
    Cardano,
    Ton,
    Inj,
    Dot,
    Icp,
    Doge,
}

#[derive(Clone, Copy)]
pub struct Network {
    pub name: &'static str,
    pub symbol: &'static str,
    pub decimals: u8,
    pub host: &'static str,
    pub slug: &'static str,
    kind: Kind,
    coin: &'static str,
}

impl Network {
    /// Stable quote identity for networks sharing the same native asset.
    pub fn market_id(&self) -> &'static str {
        if self.coin.is_empty() {
            self.slug
        } else {
            self.coin
        }
    }

    pub fn is_evm(&self) -> bool {
        matches!(self.kind, Evm(_))
    }

    pub fn account_type(&self) -> &'static str {
        match self.kind {
            Bitcoin | Blake | Zcash | Kaspa | Cardano | Doge => "HD · single address",
            Evm(_) => "EVM",
            Private => "Privacy",
            Stark | Ton => "Smart contract",
            _ => "Persistent",
        }
    }

    pub fn scope(&self) -> &'static str {
        match self.kind {
            Private => "Price only. Public addresses cannot reveal XMR balances.",
            Spot => "Spot HYPE only",
            Zcash => "Transparent t-addresses only",
            Icp => "64-character ledger account ID",
            Dot => "Asset Hub free balance",
            Tao => "Free TAO only",
            Cardano => "Single addr1 payment address",
            Bitcoin | Doge | Blake => "Confirmed address balance",
            Near => "Liquid account amount",
            Xrp => "Classic address, includes reserve",
            Ton => "Mainnet friendly address",
            _ => "Native balance",
        }
    }
    // Only equivalent, mainnet-specific APIs can share an adapter.
    pub(crate) fn backup(&self) -> Option<Self> {
        let host = match self.slug {
            "btc" => "mempool.emzy.de",
            "xbt" => "mempool.guide",
            "robinhood" => "rpc.mainnet.chain.robinhood.com",
            "eth" => "eth.drpc.org",
            "sol" if cfg!(target_arch = "wasm32") => "solana.api.pocket.network",
            "sol" => "solana-rpc.publicnode.com",
            "near" => FASTNEAR_RPC,
            "bsc" => "bsc-dataseed.bnbchain.org",
            "avax" => "api.avax.network/ext/bc/C/rpc",
            "arb" => "arbitrum-one-rpc.publicnode.com",
            "op" => "optimism-rpc.publicnode.com",
            "base" => "base-rpc.publicnode.com",
            "pol" => "polygon.drpc.org",
            "mon" => "rpc1.monad.xyz",
            "xrp" => "xrplcluster.com",
            "strk" => "mainnet.nodes.starknet.org/rpc/v0_10",
            "tao" => "bittensor-finney.api.onfinality.io/public",
            "dot" => "asset-hub.polkadot.rpc.deserve.network",
            "xlayer" => "xlayerrpc.okx.com",
            _ => return None,
        };
        Some(Self { host, ..*self })
    }
    pub fn balance_providers(&self) -> (&'static str, Option<&'static str>) {
        (self.host, self.backup().map(|n| n.host))
    }
    pub fn balance_hosts(&self) -> String {
        match self.backup() {
            Some(n) => format!("{} then {} on failure", self.host, n.host),
            None => self.host.into(),
        }
    }
    pub fn enabled(&self) -> bool {
        !self.host.is_empty()
    }
}

macro_rules! networks {
 ($(($slug:literal,$name:literal,$sym:literal,$dec:literal,$kind:expr,$host:expr,$coin:literal)),+ $(,)?) => {
 pub static NETWORKS:&[Network]=&[$(Network{slug:$slug,name:$name,symbol:$sym,decimals:$dec,kind:$kind,host:$host,coin:$coin}),+];
 };
}

networks![
    (
        "btc",
        "Bitcoin",
        "BTC",
        8,
        Bitcoin,
        "mempool.cakewallet.com",
        "bitcoin"
    ),
    ("xmr", "Monero", "XMR", 12, Private, "", "monero"),
    (
        "eth",
        "Ethereum",
        "ETH",
        18,
        Evm(1),
        "ethereum-rpc.publicnode.com",
        "ethereum"
    ),
    (
        "xbt",
        "Bitcoin Blake2b",
        "XBT",
        8,
        Blake,
        "mempool.kilombino.com",
        ""
    ),
    (
        "sol",
        "Solana",
        "SOL",
        9,
        Solana,
        if cfg!(target_arch = "wasm32") {
            "moltnode.ag/solana"
        } else {
            "api.mainnet-beta.solana.com"
        },
        "solana"
    ),
    ("zec", "Zcash", "ZEC", 8, Zcash, "api.zecblock.com", "zcash"),
    ("sui", "Sui", "SUI", 9, Sui, "graphql.mainnet.sui.io", "sui"),
    (
        "near",
        "Near Protocol",
        "NEAR",
        24,
        Near,
        FASTNEAR_API,
        "near"
    ),
    (
        "hypercore",
        "Hyperliquid",
        "HYPE",
        8,
        Spot,
        "api.hyperliquid.xyz",
        "hyperliquid"
    ),
    (
        "hyperevm",
        "HyperEVM",
        "HYPE",
        18,
        Evm(999),
        "rpc.hyperliquid.xyz/evm",
        "hyperliquid"
    ),
    ("trx", "TRON", "TRX", 6, Tron, "api.trongrid.io", "tron"),
    (
        "bsc",
        "BNB Smart Chain",
        "BNB",
        18,
        Evm(56),
        "bsc-rpc.publicnode.com",
        "binancecoin"
    ),
    (
        "avax",
        "Avalanche C-Chain",
        "AVAX",
        18,
        Evm(43114),
        "avalanche-c-chain-rpc.publicnode.com",
        "avalanche-2"
    ),
    (
        "arb",
        "Arbitrum One",
        "ETH",
        18,
        Evm(42161),
        "arb1.arbitrum.io/rpc",
        "ethereum"
    ),
    (
        "op",
        "Optimism",
        "ETH",
        18,
        Evm(10),
        "mainnet.optimism.io",
        "ethereum"
    ),
    (
        "robinhood",
        "Robinhood",
        "ETH",
        18,
        Evm(4663),
        "robinhood-rpc.publicnode.com",
        "ethereum"
    ),
    (
        "base",
        "Base",
        "ETH",
        18,
        Evm(8453),
        "mainnet.base.org",
        "ethereum"
    ),
    (
        "pol",
        "Polygon PoS",
        "POL",
        18,
        Evm(137),
        "polygon-bor-rpc.publicnode.com",
        "polygon-ecosystem-token"
    ),
    (
        "mon",
        "Monad",
        "MON",
        18,
        Evm(143),
        "rpc.monad.xyz",
        "monad"
    ),
    (
        "xrp",
        "XRP Ledger",
        "XRP",
        6,
        Xrp,
        "s1.ripple.com:51234",
        "ripple"
    ),
    (
        "strk",
        "Starknet",
        "STRK",
        18,
        Stark,
        "starknet-rpc.publicnode.com",
        "starknet"
    ),
    (
        "tao",
        "Bittensor",
        "TAO",
        9,
        Tao,
        "entrypoint-finney.opentensor.ai",
        "bittensor"
    ),
    (
        "xlm",
        "Stellar",
        "XLM",
        7,
        Stellar,
        "horizon.stellar.org",
        "stellar"
    ),
    ("kas", "Kaspa", "KAS", 8, Kaspa, "api.kaspa.org", "kaspa"),
    (
        "ada",
        "Cardano",
        "ADA",
        6,
        Cardano,
        "api.koios.rest",
        "cardano"
    ),
    (
        "ton",
        "TON",
        "GRAM",
        9,
        Ton,
        "toncenter.com",
        "the-open-network"
    ),
    (
        "inj",
        "Injective",
        "INJ",
        18,
        Inj,
        "sentry.lcd.injective.network",
        "injective-protocol"
    ),
    (
        "dot",
        "Polkadot",
        "DOT",
        10,
        Dot,
        "asset-hub-polkadot-rpc.n.dwellir.com",
        "polkadot"
    ),
    (
        "icp",
        "Internet Computer",
        "ICP",
        8,
        Icp,
        "rosetta-api.internetcomputer.org",
        "internet-computer"
    ),
    (
        "doge",
        "Dogecoin",
        "DOGE",
        8,
        Doge,
        "api.blockcypher.com",
        "dogecoin"
    ),
    (
        "xlayer",
        "X Layer",
        "OKB",
        18,
        Evm(196),
        "rpc.xlayer.tech",
        "okb"
    ),
];

#[cfg(target_arch = "wasm32")]
thread_local! {
    pub static BROWSER_TIME: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

#[cfg(any(not(target_arch = "wasm32"), feature = "browser-derivation"))]
pub mod monero;
#[cfg(any(not(target_arch = "wasm32"), feature = "browser-derivation"))]
pub mod recovery;

pub mod near;
