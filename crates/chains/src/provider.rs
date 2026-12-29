#[cfg(not(target_arch = "wasm32"))]
pub mod hyperliquid;
#[cfg(not(target_arch = "wasm32"))]
mod staking;
#[cfg(not(target_arch = "wasm32"))]
pub mod token;
use super::{Kind::*, Network, address::substrate_key};
use blake2::{Blake2b, Digest, digest::consts::U16};
use mnyawa_domain::AtomicAmount;
use num_bigint::BigUint;
use serde_json::{Value, json};
#[cfg(not(target_arch = "wasm32"))]
use std::{io::Read, time::Duration};

type Result<T> = std::result::Result<T, &'static str>;
/// A backup is attempted only after a failed primary lookup.
pub struct Lookup<T> {
    pub result: Result<T>,
    pub used_backup: bool,
}

const INVALID: &str = "Unexpected provider response";
#[cfg(not(target_arch = "wasm32"))]
pub struct Client(reqwest::blocking::Client);

// Classify the cause without exposing the URL (which may contain an address).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn transport_error(e: reqwest::Error) -> &'static str {
    use std::error::Error;
    if e.is_timeout() {
        return "Request timed out";
    }
    let mut cause = e.source();
    while let Some(err) = cause {
        let reason = err.to_string().to_ascii_lowercase();
        if reason.contains("dns")
            || reason.contains("name resolution")
            || reason.contains("lookup address")
            || reason.contains("name or service not known")
        {
            return "DNS lookup failed";
        }
        if reason.contains("certificate") || reason.contains("tls") {
            return "TLS verification failed";
        }
        if let Some(io) = err.downcast_ref::<std::io::Error>() {
            use std::io::ErrorKind::*;
            match io.kind() {
                PermissionDenied => return "Network permission denied",
                NetworkUnreachable | HostUnreachable => return "Network unreachable",
                ConnectionRefused => return "Connection refused",
                _ => {}
            }
        }
        cause = err.source();
    }
    if e.is_connect() {
        "Connection failed"
    } else {
        "HTTP transport failed"
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Client {
    pub fn new() -> Result<Self> {
        reqwest::blocking::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(8))
            .user_agent("Mnyawa/0.1")
            .build()
            .map(Self)
            .map_err(|_| "Cannot initialize HTTPS")
    }
    pub(crate) fn request(&self, url: &str, body: Option<Value>) -> Result<Value> {
        let request = match body {
            None => self.0.get(url),
            Some(v) => self
                .0
                .post(url)
                .header("Content-Type", "application/json")
                .body(v.to_string()),
        };
        let response = request.send().map_err(transport_error)?;
        match response.status().as_u16() {
            200..=299 => (),
            300..=399 => return Err("Unexpected redirect"),
            401 | 403 => return Err("Provider denied access"),
            404 => return Err("Account or endpoint not found"),
            429 => return Err("Rate limited"),
            500..=599 => return Err("Provider server error"),
            _ => return Err("Provider rejected request"),
        }
        let mut buf = Vec::new();
        response
            .take(1_048_577)
            .read_to_end(&mut buf)
            .map_err(|_| INVALID)?;
        if buf.len() > 1_048_576 {
            return Err("Response too large");
        }
        serde_json::from_slice(&buf).map_err(|_| INVALID)
    }
    pub fn balance(&self, n: &Network, a: &str) -> Result<AtomicAmount> {
        self.balance_lookup(n, a).result
    }
    pub fn balance_lookup(&self, n: &Network, a: &str) -> Lookup<AtomicAmount> {
        n.balance_lookup(a, |url, body| self.request(url, body))
    }
    pub fn price(&self, n: &Network) -> Result<(Quote, u64)> {
        self.price_lookup(n).result
    }
    pub fn price_lookup(&self, n: &Network) -> Lookup<(Quote, u64)> {
        n.price_lookup(|url| self.request(url, None))
    }
    /// Request only a public market identifier from the successful price provider.
    pub fn previous_price(
        &self,
        n: &Network,
        timestamp: u64,
        backup: bool,
    ) -> Option<(Quote, u64)> {
        n.previous_price(timestamp, backup, |url| self.request(url, None))
            .ok()
    }
}

fn nearest_usd(points: &Value, target: u64) -> Result<(Quote, u64)> {
    let (time, point) = points
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .filter_map(|row| Some((row[0].as_u64()? / 1000, row)))
        .min_by_key(|(time, _)| time.abs_diff(target))
        .ok_or(INVALID)?;
    Ok((quote(&point[1])?, time))
}

impl Network {
    pub fn previous_price(
        &self,
        timestamp: u64,
        backup: bool,
        request: impl FnOnce(&str) -> Result<Value>,
    ) -> Result<(Quote, u64)> {
        let target = timestamp.checked_sub(86_400).ok_or(INVALID)?;
        let (price, time) = if matches!(self.kind, Blake) && !backup {
            let v = request("https://xbt.live/api/series?m=price&p=24h")?;
            if v["m"] != "price" || v["unit"] != "usd" {
                return Err(INVALID);
            }
            nearest_usd(&v["points"], target)?
        } else if matches!(self.kind, Blake) {
            let host = self.price_providers().1;
            let v = request(&format!(
                "https://{host}/api/v1/historical-price?currency=USD&timestamp={target}"
            ))?;
            let item = &v["prices"][0];
            (quote(&item["USD"])?, item["time"].as_u64().ok_or(INVALID)?)
        } else if !backup {
            let key = format!("coingecko:{}", self.coin);
            let v = request(&format!(
                "https://coins.llama.fi/prices/historical/{target}/{key}"
            ))?;
            let item = &v["coins"][&key];
            (
                quote(&item["price"])?,
                item["timestamp"].as_u64().ok_or(INVALID)?,
            )
        } else if let Some((pair, key)) = self.kraken_pair() {
            let since = target.saturating_sub(600);
            let v = request(&format!(
                "https://api.kraken.com/0/public/OHLC?pair={pair}&interval=5&since={since}"
            ))?;
            if !v["error"].as_array().is_some_and(Vec::is_empty) {
                return Err(INVALID);
            }
            let (time, candle) = v["result"][key]
                .as_array()
                .ok_or(INVALID)?
                .iter()
                .filter_map(|row| Some((row[0].as_u64()?.checked_add(300)?, row)))
                .min_by_key(|(time, _)| time.abs_diff(target))
                .ok_or(INVALID)?;
            let close =
                serde_json::from_str(candle[4].as_str().ok_or(INVALID)?).map_err(|_| INVALID)?;
            (quote(&close)?, time)
        } else {
            let from = target.saturating_sub(3600);
            let to = target + 3600;
            let v = request(&format!(
                "https://api.coingecko.com/api/v3/coins/{}/market_chart/range?vs_currency=usd&from={from}&to={to}",
                self.coin
            ))?;
            nearest_usd(&v["prices"], target)?
        };
        if target.abs_diff(time) > 1800 {
            return Err("No price near the 24-hour comparison time");
        }
        Ok((price, time))
    }
}

impl Network {
    pub fn balance_with_backup(
        &self,
        a: &str,
        request: impl Fn(&str, Option<Value>) -> Result<Value>,
    ) -> Result<AtomicAmount> {
        self.balance_lookup(a, request).result
    }
    pub fn balance_lookup(
        &self,
        a: &str,
        request: impl Fn(&str, Option<Value>) -> Result<Value>,
    ) -> Lookup<AtomicAmount> {
        match self.fetch(a, &request) {
            Err(e)
                if let Some(backup) = self.backup()
                    && !matches!(
                        e,
                        "Invalid public address" | "Wrong network" | "Balance out of range"
                    ) =>
            {
                // Repeat all identity checks at the second endpoint before sending the account.
                Lookup {
                    result: backup.fetch(a, request),
                    used_backup: true,
                }
            }
            result => Lookup {
                result,
                used_backup: false,
            },
        }
    }

    pub fn price_with_backup(
        &self,
        request: impl Fn(&str) -> Result<Value>,
    ) -> Result<(Quote, u64)> {
        self.price_lookup(request).result
    }
    pub fn price_lookup(&self, request: impl Fn(&str) -> Result<Value>) -> Lookup<(Quote, u64)> {
        match self.fetch_price(&request) {
            Err(_) => Lookup {
                result: self.alternate_price(request),
                used_backup: true,
            },
            result => Lookup {
                result,
                used_backup: false,
            },
        }
    }
    // Kraken calls Bitcoin XBT. That market must never price Bitcoin Blake2b.
    fn kraken_pair(&self) -> Option<(&'static str, &'static str)> {
        match self.kind {
            Bitcoin => Some(("XBTUSD", "XXBTZUSD")),
            Private => Some(("XMRUSD", "XXMRZUSD")),
            _ => None,
        }
    }
    fn kraken_price(&self, request: impl FnOnce(&str) -> Result<Value>) -> Result<(Quote, u64)> {
        let (market, key) = self.kraken_pair().ok_or(INVALID)?;
        let v = request(&format!(
            "https://api.kraken.com/0/public/Trades?pair={market}"
        ))?;
        if !v["error"].as_array().is_some_and(Vec::is_empty) {
            return Err("Kraken lookup failed");
        }
        let last = v["result"][key]
            .as_array()
            .and_then(|trades| trades.last())
            .ok_or(INVALID)?;
        let raw = last[0].as_str().ok_or(INVALID)?;
        let price = serde_json::from_str::<Value>(raw).map_err(|_| INVALID)?;
        let timestamp = last[2].as_number().ok_or(INVALID)?.to_string();
        let seconds = timestamp.split('.').next().and_then(|t| t.parse().ok());
        Self::fresh(quote(&price)?, seconds)
    }
    fn alternate_price(&self, request: impl FnOnce(&str) -> Result<Value>) -> Result<(Quote, u64)> {
        if matches!(self.kind, Blake) {
            Self::blake_price(self.price_providers().1, request)
        } else if self.kraken_pair().is_some() {
            self.kraken_price(request)
        } else {
            self.gecko_price(request)
        }
    }
    fn gecko_price(&self, request: impl FnOnce(&str) -> Result<Value>) -> Result<(Quote, u64)> {
        let url = format!(
            "https://api.coingecko.com/api/v3/simple/price?ids={}&vs_currencies=usd&include_last_updated_at=true",
            self.coin
        );
        let v = request(&url)?;
        let item = &v[self.coin];
        Self::fresh(quote(&item["usd"])?, item["last_updated_at"].as_u64())
    }
    fn blake_price(
        host: &str,
        request: impl FnOnce(&str) -> Result<Value>,
    ) -> Result<(Quote, u64)> {
        let v = request(&format!("https://{host}/api/v1/prices"))?;
        Self::fresh(quote(&v["USD"])?, v["time"].as_u64())
    }
    fn fetch_price(&self, request: impl FnOnce(&str) -> Result<Value>) -> Result<(Quote, u64)> {
        if matches!(self.kind, Blake) {
            return Self::blake_price(self.price_providers().0, request);
        }
        let key = format!("coingecko:{}", self.coin);
        let v = request(&format!("https://coins.llama.fi/prices/current/{key}"))?;
        let item = &v["coins"][&key];
        Self::fresh(quote(&item["price"])?, item["timestamp"].as_u64())
    }
    fn fresh(price: Quote, time: Option<u64>) -> Result<(Quote, u64)> {
        #[cfg(target_arch = "wasm32")]
        let now = crate::BROWSER_TIME.get();
        #[cfg(not(target_arch = "wasm32"))]
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|_| "Check local clock")?
            .as_secs();
        let time = time.ok_or(INVALID)?;
        if time > now + 300 || now.saturating_sub(time) > 3600 {
            return Err("Quote timestamp outside the last hour");
        }
        Ok((price, time))
    }
}

/// USD per coin in trillionths of a dollar.
pub struct Quote(pub u128);
impl Quote {
    pub fn display(&self) -> String {
        let s = AtomicAmount(self.0).display_units(12);
        let end = s.trim_end_matches('0').len().max(s.len() - 10);
        s[..end].to_string()
    }
}
fn quote(v: &Value) -> Result<Quote> {
    let text = v.as_number().ok_or(INVALID)?.to_string();
    let (base, exp) = match text.split_once(['e', 'E']) {
        Some((b, e)) => (b, e.parse::<i8>().map_err(|_| INVALID)?),
        None => (text.as_str(), 0),
    };
    let (whole, frac) = base.split_once('.').unwrap_or((base, ""));
    let digits = format!("{whole}{frac}")
        .parse::<u128>()
        .map_err(|_| INVALID)?;
    let shift = 12 + i32::from(exp) - frac.len() as i32;
    let scale = 10u128.checked_pow(shift.unsigned_abs()).ok_or(INVALID)?;
    let n = if shift >= 0 {
        digits.checked_mul(scale).ok_or(INVALID)?
    } else {
        digits / scale
    };
    if n == 0 {
        return Err("No usable price");
    }
    Ok(Quote(n))
}
pub trait BaseUnits {
    fn units(self) -> BigUint;
}

impl BaseUnits for AtomicAmount {
    fn units(self) -> BigUint {
        self.0.into()
    }
}

impl BaseUnits for BigUint {
    fn units(self) -> BigUint {
        self
    }
}

fn cent_ratio(amount: impl BaseUnits, decimals: u8, q: &Quote) -> (BigUint, BigUint) {
    let divisor = BigUint::from(10u8).pow(u32::from(decimals) + 10);
    (amount.units() * q.0, divisor)
}

pub fn usd_balance(amount: impl BaseUnits, decimals: u8, q: &Quote) -> String {
    format_usd(cent_ratio(amount, decimals, q))
}

/// Align powers of ten before adding, then round the portfolio once.
fn usd_ratio(
    holdings: impl Iterator<Item = (impl BaseUnits, u8, Quote)>,
) -> Option<(BigUint, BigUint)> {
    holdings
        .map(|(amount, decimals, price)| cent_ratio(amount, decimals, &price))
        .reduce(|(sum, scale), (value, divisor)| {
            if scale < divisor {
                (sum * (&divisor / scale) + value, divisor)
            } else {
                (sum + value * (&scale / divisor), scale)
            }
        })
}

pub fn total_usd(holdings: impl Iterator<Item = (impl BaseUnits, u8, Quote)>) -> Option<String> {
    usd_ratio(holdings).map(format_usd)
}

pub fn usd_order(holdings: impl Iterator<Item = (impl BaseUnits, u8, Quote)>) -> Option<BigUint> {
    // Token precision is a u8. Use one common scale even across separate sort keys.
    let precision = u8::MAX;
    let scale = BigUint::from(10u8).pow(u32::from(precision) + 10);
    usd_ratio(holdings).map(|(amount, divisor)| amount * scale / divisor)
}

fn format_usd((numerator, divisor): (BigUint, BigUint)) -> String {
    if numerator != BigUint::default() && numerator < divisor {
        return "<$0.01".into();
    }
    format!("${}", format_cents(numerator, divisor))
}

pub fn valuation(amount: AtomicAmount, decimals: u8, q: &Quote) -> String {
    let (numerator, divisor) = cent_ratio(amount, decimals, q);
    format_cents(numerator, divisor)
}

pub(crate) fn format_cents(numerator: BigUint, divisor: BigUint) -> String {
    let cents = (numerator + &divisor / 2u8) / divisor;
    let mut digits = format!("{cents:03}");
    digits.insert(digits.len() - 2, '.');
    digits
}
fn uint(v: &Value) -> Result<u128> {
    let s = if let Some(s) = v.as_str() {
        s.to_owned()
    } else {
        v.as_number().ok_or(INVALID)?.to_string()
    };
    if !s.bytes().all(|b| b.is_ascii_digit()) {
        return Err(INVALID);
    }
    s.parse().map_err(|_| INVALID)
}
fn hexnum(v: &Value) -> Result<u128> {
    let s = v
        .as_str()
        .and_then(|s| s.strip_prefix("0x"))
        .ok_or(INVALID)?;
    if !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(INVALID);
    }
    u128::from_str_radix(s, 16).map_err(|_| INVALID)
}
fn decimal(v: &Value, dec: u8) -> Result<u128> {
    let s = v.as_str().ok_or(INVALID)?;
    let (w, f) = s.split_once('.').unwrap_or((s, ""));
    let width = usize::from(dec);
    if w.is_empty() || f.len() > width || !w.bytes().chain(f.bytes()).all(|b| b.is_ascii_digit()) {
        return Err(INVALID);
    }
    format!("{w}{f:0<width$}").parse().map_err(|_| INVALID)
}

impl Network {
    pub fn price_providers(&self) -> (&'static str, &'static str) {
        if matches!(self.kind, Blake) {
            ("xbt.live", self.host)
        } else if self.kraken_pair().is_some() {
            ("coins.llama.fi", "api.kraken.com")
        } else {
            ("coins.llama.fi", "api.coingecko.com")
        }
    }
    pub fn price_host(&self) -> String {
        let (primary, backup) = self.price_providers();
        format!("{primary} then {backup} on failure")
    }
    fn fetch(
        &self,
        a: &str,
        request: impl Fn(&str, Option<Value>) -> Result<Value>,
    ) -> Result<AtomicAmount> {
        if !self.validate(a) {
            return Err("Invalid public address");
        }
        let url = format!("https://{}", self.host);
        let get = |path: &str| request(&format!("{url}{path}"), None);
        let post = |path: &str, body| request(&format!("{url}{path}"), Some(body));
        let rpc = |method: &str, params: Value| -> Result<Value> {
            let mut v = post(
                "",
                json!({"jsonrpc":"2.0","id":1,"method":method,"params":params}),
            )?;
            if v["id"] != 1
                || v["jsonrpc"] != "2.0"
                || !v["error"].is_null()
                || v.get("result").is_none()
            {
                return Err("RPC lookup failed");
            }
            Ok(v["result"].take())
        };
        let units = match self.kind {
            Private => return Err("Unavailable"),
            Evm(id) => {
                if hexnum(&rpc("eth_chainId", json!([]))?)? != u128::from(id) {
                    return Err("Wrong network");
                }
                hexnum(&rpc("eth_getBalance", json!([a, "latest"]))?)?
            }
            Bitcoin | Blake => {
                let v = get(&format!("/api/address/{a}"))?;
                if !v["address"]
                    .as_str()
                    .is_some_and(|addr| self.same_address(addr, a))
                {
                    return Err(INVALID);
                }
                let s = &v["chain_stats"];
                uint(&s["funded_txo_sum"])?
                    .checked_sub(uint(&s["spent_txo_sum"])?)
                    .ok_or(INVALID)?
            }
            Solana => uint(&rpc("getBalance", json!([a,{"commitment":"finalized"}]))?["value"])?,
            Zcash => {
                let v = get(&format!("/v1/addresses/{a}"))?;
                if v.get("data").is_some_and(Value::is_null) {
                    return Err("Zcash address data unavailable");
                }
                if v["data"]["address"] != a {
                    return Err(INVALID);
                }
                let data = &v["data"];
                uint(
                    data.get("balanceZat")
                        .or_else(|| data.get("balance"))
                        .ok_or("Zcash balance missing")?,
                )?
            }
            Sui => {
                let v = post(
                    "/graphql",
                    json!({"query":"query Balance($a: SuiAddress!) { address(address: $a) { balance(coinType: \"0x2::sui::SUI\") { totalBalance } } }","variables":{"a":a}}),
                )?;
                if !v["errors"].is_null() {
                    return Err(INVALID);
                }
                uint(&v["data"]["address"]["balance"]["totalBalance"])?
            }
            Near if self.host == super::FASTNEAR_API => {
                let v = get(&format!("/v1/account/{a}/full"))?;
                if v["account_id"] != a || !v["error"].is_null() {
                    return Err(INVALID);
                }
                uint(&v["state"]["balance"])?
            }
            Near => uint(
                &rpc(
                    "query",
                    json!({"request_type":"view_account","finality":"final","account_id":a}),
                )?["amount"],
            )?,
            Spot => {
                let v = post("/info", json!({"type":"spotClearinghouseState","user":a}))?;
                let rows = v["balances"].as_array().ok_or(INVALID)?;
                if rows.iter().any(|row| row["coin"].as_str().is_none()) {
                    return Err(INVALID);
                }
                match rows.iter().find(|row| row["coin"] == "HYPE") {
                    Some(row) => decimal(&row["total"], self.decimals)?,
                    None => 0,
                }
            }
            Tron => {
                let v = post("/wallet/getaccount", json!({"address":a,"visible":true}))?;
                if v.as_object().is_some_and(|o| o.is_empty()) {
                    return Err("TRON account not found");
                }
                if v["address"] != a {
                    return Err("TRON account unavailable");
                }
                match v.get("balance") {
                    Some(x) => uint(x)?,
                    None => 0,
                }
            }
            Xrp => {
                let v = post(
                    "",
                    json!({"method":"account_info","params":[{"account":a,"ledger_index":"validated"}]}),
                )?;
                let r = &v["result"];
                if r["error"] == "actNotFound" {
                    return Err("XRP account not found");
                }
                if r["validated"] != true || r["account_data"]["Account"] != a {
                    return Err(INVALID);
                }
                uint(&r["account_data"]["Balance"])?
            }
            Stark => {
                if rpc("starknet_chainId", json!([]))? != "0x534e5f4d41494e" {
                    return Err("Wrong network");
                }
                let mut selector = sha3::Keccak256::digest(b"balanceOf");
                selector[0] &= 3;
                let r = rpc(
                    "starknet_call",
                    json!([{"contract_address":"0x04718f5a0fc34cc1af16a1cdee98ffb20c31f5cd61d6ab07201858f4287c938d","entry_point_selector":format!("0x{}",hex::encode(selector)),"calldata":[a]},"latest"]),
                )?;
                if hexnum(&r[1])? != 0 {
                    return Err("Balance out of range");
                }
                hexnum(&r[0])?
            }
            Tao | Dot => {
                let tao = matches!(self.kind, Tao);
                let key = substrate_key(a, tao).ok_or(INVALID)?;
                let hash = Blake2b::<U16>::digest(&key);
                // System.Account, Blake2_128Concat. Four u32 counters precede free.
                let path = format!(
                    "0x26aa394eea5630e07c48ae0c9558cef7b99d880ec681799c0cf30e8886371da9{}{}",
                    hex::encode(hash),
                    hex::encode(key)
                );
                let v = rpc("state_getStorage", json!([path]))?;
                if v.is_null() {
                    return Ok(AtomicAmount(0));
                }
                let b = hex::decode(
                    v.as_str()
                        .and_then(|s| s.strip_prefix("0x"))
                        .ok_or(INVALID)?,
                )
                .map_err(|_| INVALID)?;
                let size = if tao { 8 } else { 16 };
                let mut bytes = [0; 16];
                bytes[..size].copy_from_slice(b.get(16..16 + size).ok_or(INVALID)?);
                u128::from_le_bytes(bytes)
            }
            Stellar => {
                let v = get(&format!("/accounts/{a}"))?;
                if v["account_id"] != a {
                    return Err(INVALID);
                }
                let row = v["balances"]
                    .as_array()
                    .and_then(|rows| rows.iter().find(|row| row["asset_type"] == "native"))
                    .ok_or(INVALID)?;
                decimal(&row["balance"], 7)?
            }
            Kaspa => {
                let v = get(&format!("/addresses/{a}/balance"))?;
                if v["address"] != a {
                    return Err(INVALID);
                }
                uint(&v["balance"])?
            }
            Cardano => {
                let v = post("/api/v1/address_info", json!({"_addresses":[a]}))?;
                if v.as_array().is_some_and(Vec::is_empty) {
                    return Err("Cardano address not found");
                }
                if v[0]["address"] != a {
                    return Err(INVALID);
                }
                uint(&v[0]["balance"])?
            }
            Ton => {
                let encoded = a.replace('+', "%2B").replace('/', "%2F");
                let v = get(&format!("/api/v2/getAddressBalance?address={encoded}"))?;
                if v["ok"] != true {
                    return Err(INVALID);
                }
                uint(&v["result"])?
            }
            Inj => {
                let v = get(&format!(
                    "/cosmos/bank/v1beta1/balances/{a}/by_denom?denom=inj"
                ))?;
                if v["balance"]["denom"] != "inj" {
                    return Err(INVALID);
                }
                uint(&v["balance"]["amount"])?
            }
            Icp => {
                let v = post(
                    "/account/balance",
                    json!({"network_identifier":{"blockchain":"Internet Computer","network":"00000000000000020101"},"account_identifier":{"address":a}}),
                )?;
                let b = &v["balances"][0];
                if b["currency"]["symbol"] != "ICP" || b["currency"]["decimals"] != 8 {
                    return Err(INVALID);
                }
                uint(&b["value"])?
            }
            Doge => {
                let v = get(&format!("/v1/doge/main/addrs/{a}/balance"))?;
                if v["address"] != a {
                    return Err(INVALID);
                }
                uint(&v["balance"])?
            }
        };
        Ok(AtomicAmount(units))
    }
}

#[cfg(test)]
#[path = "fixtures.rs"]
mod fixtures;
