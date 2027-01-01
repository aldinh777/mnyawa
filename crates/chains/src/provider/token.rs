//! Explicit, read-only contract and mint lookups. Never enumerate a wallet's assets.
#[cfg(not(target_arch = "wasm32"))]
use super::Client;
use super::{INVALID, Lookup, Network, Quote, Result, hexnum, quote};
use crate::Kind;
use num_bigint::BigUint;
use serde_json::{Value, json};
use std::collections::BTreeSet;

const SPL: &str = "TokenkegQfeZyiNwAJbNbGKPFXCWuBvf9Ss623VQ5DA";
const TOKEN_2022: &str = "TokenzQdBNbLqP5VEhdkAS6EPFLC1PHnBqCXEpPxuEb";
const UNSUPPORTED: &str = "Unsupported token or missing decimals";

pub struct TokenBalance {
    pub units: BigUint,
    pub decimals: u8,
    pub symbol: Option<String>,
}

struct VerifiedMint {
    program: String,
    decimals: u8,
    ticker: Option<String>,
}

pub struct TokenReadings {
    pub mint_decimals: Option<u8>,
    pub balance: Lookup<TokenBalance>,
    pub price: Result<(Quote, u64)>,
    pub previous: Option<(Quote, u64)>,
    pub symbol: Option<String>,
}

pub fn valid_symbol(s: &str) -> bool {
    (1..=16).contains(&s.len())
        && s.bytes().any(|b| b.is_ascii_alphanumeric())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-$".contains(&b))
}

fn alternate_rpc(error: &str) -> bool {
    matches!(
        error,
        "Token RPC lookup failed" | "Network or browser access failed"
    )
}

fn symbol(v: &Value) -> Option<String> {
    v.as_str().filter(|s| valid_symbol(s)).map(str::to_owned)
}

fn abi_bytes(v: &Value) -> Result<Vec<u8>> {
    let hex = v
        .as_str()
        .and_then(|s| s.strip_prefix("0x"))
        .ok_or(UNSUPPORTED)?;
    if !matches!(hex.len(), 64 | 192) {
        return Err(UNSUPPORTED);
    }
    hex::decode(hex).map_err(|_| UNSUPPORTED)
}

fn word(v: &Value) -> Result<[u8; 32]> {
    abi_bytes(v)?.try_into().map_err(|_| UNSUPPORTED)
}

fn abi_symbol(v: &Value) -> Option<String> {
    let bytes = abi_bytes(v).ok()?;
    let (data, len) = if bytes.len() == 32 {
        (&bytes[..], bytes.iter().position(|&b| b == 0).unwrap_or(32))
    } else {
        if bytes[..31] != [0; 31] || bytes[31] != 32 || bytes[32..63] != [0; 31] {
            return None;
        }
        (&bytes[64..], usize::from(bytes[63]))
    };
    if data.get(len..)?.iter().any(|&b| b != 0) {
        return None;
    }
    let s = std::str::from_utf8(&data[..len]).ok()?;
    valid_symbol(s).then(|| s.into())
}

impl Network {
    pub fn supports_tokens(&self) -> bool {
        matches!(self.kind, Kind::Evm(_) | Kind::Solana | Kind::Near)
    }

    pub fn token_providers(&self) -> (&'static str, Option<&'static str>) {
        if matches!(self.kind, Kind::Near) {
            (crate::FASTNEAR_RPC, None)
        } else {
            self.balance_providers()
        }
    }

    /// Ordered RPCs shared by token lookups and the browser disclosure.
    pub fn token_hosts(&self) -> Vec<&'static str> {
        let (primary, backup) = self.token_providers();
        let mut hosts = vec![primary];
        hosts.extend(backup);
        hosts
    }

    pub fn token_id(&self, id: &str) -> Result<String> {
        if !self.supports_tokens()
            || !self.validate(id)
            || (self.is_evm() && id[2..].bytes().all(|b| b == b'0'))
        {
            return Err(if matches!(self.kind, Kind::Near) {
                "Invalid NEAR contract ID"
            } else {
                "Invalid token contract or mint"
            });
        }
        Ok(if self.is_evm() {
            id.to_ascii_lowercase()
        } else {
            id.into()
        })
    }

    fn token_market(&self, id: &str) -> Result<String> {
        let chain = match self.slug {
            "eth" => "ethereum",
            "sol" => "solana",
            "near" => "near",
            "arb" => "arbitrum",
            "op" => "optimism",
            "pol" => "polygon",
            "mon" => "monad",
            "hyperevm" => "hyperliquid",
            "bsc" | "avax" | "base" | "xlayer" | "robinhood" => self.slug,
            _ => return Err("Token price unavailable"),
        };
        Ok(format!("{chain}:{id}"))
    }

    fn token_balance(
        &self,
        owner: &str,
        id: &str,
        metadata: bool,
        verified_mint: &mut Option<VerifiedMint>,
        request: &impl Fn(&str, Option<Value>) -> Result<Value>,
    ) -> Result<TokenBalance> {
        let url = format!("https://{}", self.host);
        let rpc = |method: &str, params: Value| {
            let mut v = request(
                &url,
                Some(json!({"jsonrpc":"2.0","id":1,"method":method,"params":params})),
            )?;
            if v["id"] != 1
                || v["jsonrpc"] != "2.0"
                || !v["error"].is_null()
                || v["result"].is_null()
            {
                return Err("Token RPC lookup failed");
            }
            Ok(v["result"].take())
        };
        match self.kind {
            Kind::Evm(chain) => {
                if hexnum(&rpc("eth_chainId", json!([]))?)? != u128::from(chain) {
                    return Err("Wrong network");
                }
                let call = |data: &str| rpc("eth_call", json!([{"to":id,"data":data},"latest"]));
                let d = word(&call("0x313ce567")?)?;
                if d[..31] != [0; 31] {
                    return Err(UNSUPPORTED);
                }
                let units = BigUint::from_bytes_be(&word(&call(&format!(
                    "0x70a08231{:0>64}",
                    &owner[2..]
                ))?)?);
                let symbol = if metadata {
                    call("0x95d89b41").ok().as_ref().and_then(abi_symbol)
                } else {
                    None
                };
                Ok(TokenBalance {
                    units,
                    decimals: d[31],
                    symbol,
                })
            }
            Kind::Near => {
                let view = |method: &str, args: Value| -> Result<Value> {
                    let args = data_encoding::BASE64.encode(args.to_string().as_bytes());
                    let mut v = rpc(
                        "query",
                        json!({"request_type":"call_function","finality":"final","account_id":id,"method_name":method,"args_base64":args}),
                    )?;
                    let bytes: Vec<u8> =
                        serde_json::from_value(v["result"].take()).map_err(|_| INVALID)?;
                    serde_json::from_slice(&bytes).map_err(|_| INVALID)
                };
                let info = view("ft_metadata", json!({}))?;
                let decimals = u8::try_from(info["decimals"].as_u64().ok_or(UNSUPPORTED)?)
                    .map_err(|_| UNSUPPORTED)?;
                let amount = view("ft_balance_of", json!({"account_id":owner}))?;
                let raw = amount.as_str().ok_or(INVALID)?;
                if !raw.bytes().all(|c| c.is_ascii_digit()) {
                    return Err(INVALID);
                }
                let units = raw.parse::<u128>().map_err(|_| "Balance out of range")?;
                Ok(TokenBalance {
                    units: units.into(),
                    decimals,
                    symbol: symbol(&info["symbol"]),
                })
            }
            Kind::Solana => {
                let config = json!({"commitment":"finalized","encoding":"jsonParsed"});
                // Keep the validated mint for this lookup if only the owner call needs a backup.
                if verified_mint.is_none() {
                    let mint = match rpc("getAccountInfo", json!([id, config])) {
                        Err(e) if cfg!(target_arch = "wasm32") && alternate_rpc(e) => {
                            let mut batch = rpc("getMultipleAccounts", json!([[id], config]))?;
                            let rows = batch["value"]
                                .as_array_mut()
                                .filter(|a| a.len() == 1)
                                .ok_or(INVALID)?;
                            json!({"value":rows[0].take()})
                        }
                        result => result?,
                    };
                    let value = &mint["value"];
                    let program = value["owner"].as_str().ok_or(UNSUPPORTED)?;
                    let data = &value["data"]["parsed"];
                    let info = &data["info"];
                    if !matches!(program, SPL | TOKEN_2022)
                        || data["type"] != "mint"
                        || info["isInitialized"] != true
                    {
                        return Err(UNSUPPORTED);
                    }
                    let decimals = u8::try_from(info["decimals"].as_u64().ok_or(UNSUPPORTED)?)
                        .map_err(|_| UNSUPPORTED)?;
                    let mut ticker = None;
                    if let Some(extensions) = info.get("extensions") {
                        for ext in extensions.as_array().ok_or(INVALID)? {
                            match ext["extension"].as_str() {
                                Some("tokenMetadata") if ext["state"]["mint"] == id => {
                                    ticker = symbol(&ext["state"]["symbol"])
                                }
                                Some(
                                    "scaledUiAmount"
                                    | "scaledUiAmountConfig"
                                    | "interestBearingConfig"
                                    | "confidentialTransferMint",
                                ) => return Err("Unsupported token balance extension"),
                                _ => {}
                            }
                        }
                    }
                    *verified_mint = Some(VerifiedMint {
                        program: program.into(),
                        decimals,
                        ticker,
                    });
                }
                let mint = verified_mint.as_ref().ok_or(INVALID)?;
                let program = mint.program.clone();
                let decimals = mint.decimals;
                let ticker = mint.ticker.clone();
                if !cfg!(target_arch = "wasm32") {
                    *verified_mint = None;
                }
                let list = match rpc("getTokenAccountsByOwner", json!([owner,{"mint":id},config])) {
                    Err(e)
                        if cfg!(target_arch = "wasm32")
                            && (alternate_rpc(e) || e == "Provider refused the request") =>
                    {
                        // Some public RPCs restrict owner lookups. Both token programs
                        // start the account with the mint and the owner, in that order.
                        rpc(
                            "getProgramAccounts",
                            json!([program,{
                                "encoding":"jsonParsed","commitment":"finalized","withContext":true,
                                "filters":[{"memcmp":{"offset":0,"bytes":id}},{"memcmp":{"offset":32,"bytes":owner}}]
                            }]),
                        )?
                    }
                    result => result?,
                };
                let mut units = 0u64;
                let mut seen = BTreeSet::new();
                for row in list["value"].as_array().ok_or(INVALID)? {
                    let key = row["pubkey"].as_str().ok_or(INVALID)?;
                    let parsed = &row["account"]["data"]["parsed"];
                    let a = &parsed["info"];
                    let amount = &a["tokenAmount"];
                    if !self.validate(key)
                        || !seen.insert(key)
                        || row["account"]["owner"] != program
                        || parsed["type"] != "account"
                        || a["mint"] != id
                        || a["owner"] != owner
                        || !matches!(a["state"].as_str(), Some("initialized" | "frozen"))
                        || amount["decimals"] != decimals
                    {
                        return Err(INVALID);
                    }
                    let raw = amount["amount"].as_str().ok_or(INVALID)?;
                    if !raw.bytes().all(|b| b.is_ascii_digit()) {
                        return Err(INVALID);
                    }
                    units = units
                        .checked_add(raw.parse::<u64>().map_err(|_| INVALID)?)
                        .ok_or("Balance out of range")?;
                }
                Ok(TokenBalance {
                    units: units.into(),
                    decimals,
                    symbol: ticker,
                })
            }
            _ => Err(UNSUPPORTED),
        }
    }

    pub fn token_with(
        &self,
        owner: &str,
        id: &str,
        preview: bool,
        request: impl Fn(&str, Option<Value>) -> Result<Value>,
    ) -> Result<TokenReadings> {
        let id = self.token_id(id)?;
        if !self.validate(owner) {
            return Err("Invalid public address");
        }
        let mut verified_mint = None;
        let mut hosts = self.token_hosts().into_iter();
        let mut provider = Self {
            host: hosts.next().ok_or(UNSUPPORTED)?,
            ..*self
        };
        let mut used_backup = false;
        let result = loop {
            let result = provider.token_balance(owner, &id, preview, &mut verified_mint, &request);
            if matches!(
                result,
                Ok(_)
                    | Err("Wrong network"
                        | "Balance out of range"
                        | "Unsupported token balance extension")
            ) {
                break result;
            }
            let Some(host) = hosts.next() else {
                break result;
            };
            provider.host = host;
            used_backup = true;
        };
        // An inaccessible owner query does not invalidate an already checked mint.
        let mint_decimals = verified_mint.as_ref().map(|m| m.decimals);
        if preview
            && let Err(e) = result
            && !(mint_decimals.is_some()
                && (alternate_rpc(e)
                    || matches!(
                        e,
                        "Provider refused the request"
                            | "Rate limited"
                            | "Provider timed out"
                            | "Provider response too large"
                    )))
        {
            return Err(e);
        }
        let balance = Lookup {
            result,
            used_backup,
        };
        let key = self.token_market(&id)?;
        let item = |path: &str| {
            let mut response =
                request(&format!("https://coins.llama.fi/prices/{path}/{key}"), None)?;
            let entry = response
                .get_mut("coins")
                .ok_or(INVALID)?
                .get_mut(&key)
                .ok_or("No token quote")?
                .take();
            if let Some(d) = entry.get("decimals")
                && let Some(decimals) = balance
                    .result
                    .as_ref()
                    .ok()
                    .map(|b| b.decimals)
                    .or(mint_decimals)
                && *d != decimals
            {
                return Err(INVALID);
            }
            Ok(entry)
        };
        let mut symbol = None;
        let price = item("current").and_then(|v| {
            symbol = self::symbol(&v["symbol"]);
            Network::fresh(quote(&v["price"])?, v["timestamp"].as_u64())
        });
        let previous = price.as_ref().ok().and_then(|(_, time)| {
            let target = time.checked_sub(86_400)?;
            let v = item(&format!("historical/{target}")).ok()?;
            if v["timestamp"].as_u64()?.abs_diff(target) > 1800 {
                return None;
            }
            Some((quote(&v["price"]).ok()?, v["timestamp"].as_u64()?))
        });
        let symbol = verified_mint.and_then(|m| m.ticker).or(symbol);
        Ok(TokenReadings {
            mint_decimals,
            balance,
            price,
            previous,
            symbol,
        })
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Client {
    pub fn token(
        &self,
        network: &Network,
        owner: &str,
        id: &str,
        preview: bool,
    ) -> Result<TokenReadings> {
        network.token_with(owner, id, preview, |url, body| self.request(url, body))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn network(slug: &str) -> &'static Network {
        crate::NETWORKS.iter().find(|n| n.slug == slug).unwrap()
    }
    fn rpc(result: Value) -> Value {
        json!({"jsonrpc":"2.0","id":1,"result":result})
    }

    #[test]
    fn token_near_uses_final_views_and_exact_contract_quotes() {
        let near = network("near");
        let owner = "owner.near";
        let contract = "sample.ft.near";
        for bad in [
            "bad/name.near",
            "bad..near",
            "Mixed.near",
            "https://example.org",
        ] {
            assert!(
                near.token_with(owner, bad, true, |_, _| panic!(
                    "invalid ID reached provider"
                ))
                .is_err()
            );
        }
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let lookup = |amount: Value, decimals: Value, preview: bool| {
            near.token_with(owner, contract, preview, |url, body| {
                if let Some(req) = body {
                    assert_eq!(url, "https://free.rpc.fastnear.com");
                    assert_eq!(req["method"], "query");
                    let p = &req["params"];
                    assert_eq!(p["request_type"], "call_function");
                    assert_eq!(p["finality"], "final");
                    assert_eq!(p["account_id"], contract);
                    let bytes = data_encoding::BASE64
                        .decode(p["args_base64"].as_str().unwrap().as_bytes())
                        .unwrap();
                    let args: Value = serde_json::from_slice(&bytes).unwrap();
                    let result = match p["method_name"].as_str().unwrap() {
                        "ft_metadata" => {
                            assert_eq!(args, json!({}));
                            json!({"symbol":"TEST","decimals":decimals})
                        }
                        "ft_balance_of" => {
                            assert_eq!(args, json!({"account_id":owner}));
                            amount.clone()
                        }
                        _ => panic!("unexpected view method"),
                    };
                    return Ok(rpc(json!({"result":serde_json::to_vec(&result).unwrap()})));
                }
                assert!(!url.contains(owner));
                let key = format!("near:{contract}");
                let time = if url == format!("https://coins.llama.fi/prices/current/{key}") {
                    now
                } else {
                    assert_eq!(
                        url,
                        format!(
                            "https://coins.llama.fi/prices/historical/{}/{key}",
                            now - 86400
                        )
                    );
                    now - 86400
                };
                Ok(json!({"coins":{(key):{"price":2,"timestamp":time,"decimals":24}}}))
            })
        };
        let reading = lookup(json!(u128::MAX.to_string()), json!(24), true).unwrap();
        let b = reading.balance.result.unwrap();
        assert_eq!(b.units, BigUint::from(u128::MAX));
        assert_eq!(b.decimals, 24);
        assert_eq!(b.symbol.as_deref(), Some("TEST"));
        assert!(reading.price.is_ok() && reading.previous.is_some());
        for bad in [
            json!("-1"),
            json!(1),
            json!("1.2"),
            json!("340282366920938463463374607431768211456"),
        ] {
            assert!(lookup(bad, json!(24), true).is_err());
        }
        assert!(lookup(json!("0"), json!(256), true).is_err());
        let zero = lookup(json!("0"), json!(6), false).unwrap();
        assert_eq!(zero.balance.result.unwrap().units, BigUint::default());
        assert!(zero.price.is_err());
    }

    #[test]
    fn token_evm_checks_chain_before_disclosure_and_prices_by_contract() {
        let eth = network("eth");
        let owner = format!("0x{}", "af".repeat(20));
        let contract = format!("0x{}", "bc".repeat(20));
        assert!(eth.token_id("0x00").is_err());
        assert!(network("hypercore").token_id(&contract).is_err());
        assert!(
            network("base")
                .token_market(&contract)
                .unwrap()
                .starts_with("base:")
        );
        assert!(
            eth.token_with(&owner, &contract, true, |url, body| {
                assert_eq!(url, format!("https://{}", eth.host));
                assert_eq!(body.unwrap()["method"], "eth_chainId");
                Ok(rpc(json!("0x2")))
            })
            .is_err()
        );
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let key = format!("ethereum:{contract}");
        let reading = eth
            .token_with(&owner, &contract, true, |url, body| {
                if let Some(req) = body {
                    if req["method"] == "eth_chainId" {
                        return Ok(rpc(json!("0x1")));
                    }
                    assert_eq!(req["method"], "eth_call");
                    assert_eq!(req["params"][0]["to"], contract);
                    let data = req["params"][0]["data"].as_str().unwrap();
                    let result = match data {
                        "0x313ce567" => format!("0x{:064x}", 6),
                        "0x95d89b41" => format!("0x{:064x}{:064x}{:0<64}", 32, 4, "55534443"),
                        _ => {
                            assert_eq!(
                                data,
                                format!("0x70a08231{}{}", "0".repeat(24), &owner[2..])
                            );
                            format!("0x{}", "ff".repeat(32))
                        }
                    };
                    return Ok(rpc(json!(result)));
                }
                assert!(!url.contains(&owner));
                let time = if url == format!("https://coins.llama.fi/prices/current/{key}") {
                    now
                } else {
                    assert_eq!(
                        url,
                        format!(
                            "https://coins.llama.fi/prices/historical/{}/{key}",
                            now - 86400
                        )
                    );
                    now - 86400
                };
                Ok(json!({"coins":{(key.clone()):{"price":1,"timestamp":time,"decimals":6}}}))
            })
            .unwrap();
        let b = reading.balance.result.unwrap();
        assert_eq!(b.symbol.as_deref(), Some("USDC"));
        assert_eq!(b.units.bits(), 256);
        assert_eq!(reading.price.unwrap().0.0, 1_000_000_000_000);
        assert!(reading.previous.is_some());
        assert_eq!(
            abi_symbol(&json!(format!("0x{:0<64}", "4c494e4b"))).as_deref(),
            Some("LINK")
        );
        assert!(abi_symbol(&json!(format!("0x{:0<64}", "1b5b"))).is_none());
        assert!(abi_symbol(&json!("0x1234")).is_none());
        assert!(word(&json!("0x")).is_err());
    }

    #[test]
    fn token_solana_filters_by_mint_and_sums_only_valid_accounts() {
        let sol = network("sol");
        let key = |b: u8| bs58::encode([b; 32]).into_string();
        let owner = key(1);
        let mint = key(2);
        for program in [SPL, TOKEN_2022] {
            let row = |b: u8| {
                json!({"pubkey":key(b),"account":{"owner":program,"data":{"parsed":{"type":"account","info":{
                    "mint":mint,"owner":owner,"state":"initialized","tokenAmount":{"amount":"123","decimals":6}
                }}}}})
            };
            let fetch = |accounts: Value| {
                sol.token_with(&owner,&mint,true,|url,body|{
                let Some(body)=body else {
                    assert!(url.ends_with(&format!("solana:{mint}")));
                    return Ok(json!({"coins":{}}));
                };
                match body["method"].as_str().unwrap(){
                    "getAccountInfo"=>{assert_eq!(body["params"][0],mint);Ok(rpc(json!({"value":{"owner":program,"data":{"parsed":{"type":"mint","info":{"decimals":6,"isInitialized":true}}}}})))}
                    "getTokenAccountsByOwner"=>{assert_eq!(body["params"][0],owner);assert_eq!(body["params"][1],json!({"mint":mint}));Ok(rpc(json!({"value":accounts})))}
                    _=>panic!("unexpected RPC")
                }
            })
            };
            let r = fetch(json!([row(3), row(4)])).unwrap();
            assert_eq!(r.balance.result.unwrap().units, BigUint::from(246u32));
            assert!(r.price.is_err());
            assert_eq!(
                fetch(json!([])).unwrap().balance.result.unwrap().units,
                BigUint::default()
            );
            assert!(fetch(json!([row(3), row(3)])).is_err());
            let mut bad = row(3);
            bad["account"]["data"]["parsed"]["info"]["mint"] = json!(key(5));
            assert!(fetch(json!([bad])).is_err());
        }
    }
}
