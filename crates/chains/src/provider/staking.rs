//! Read-only native staking. Never use a provider-supplied URL.
use super::*;
use serde_json::Value;
#[cfg(not(target_arch = "wasm32"))]
use std::cell::RefCell;
use std::collections::BTreeSet;
mod evm;
mod substrate;

type Request<'a> = dyn Fn(&str, Option<Value>) -> Result<Value> + 'a;
type Amount = Result<u128>;

impl Network {
    pub fn stake_link(&self) -> Option<(&'static str, &'static str)> {
        Some(match self.slug {
            "eth" => ("Validator index", "ethereum-beacon-api.publicnode.com"),
            "avax" => ("P-Chain address", "api.avax.network"),
            "pol" => (
                "ValidatorShare contract on Ethereum",
                "ethereum-rpc.publicnode.com",
            ),
            "strk" => ("STRK pool contract", self.host),
            "ton" => ("Nominator pool address", self.host),
            "icp" => ("Neuron staking account ID", self.host),
            _ => return None,
        })
    }

    pub fn valid_stake_id(&self, id: &str) -> bool {
        match self.slug {
            "eth" => id.parse::<u64>().is_ok_and(|i| i.to_string() == id),
            "avax" => id.strip_prefix("P-").is_some_and(|s| {
                s.starts_with("avax1")
                    && bech32::primitives::decode::CheckedHrpstring::new::<bech32::Bech32>(s)
                        .is_ok_and(|v| v.byte_iter().count() == 20)
            }),
            "strk" => id.strip_prefix("0x").is_some_and(|s| {
                !s.is_empty() && s.len() <= 64 && self.validate(&format!("0x{s:0>64}"))
            }),
            "pol" | "ton" | "icp" => self.validate(id),
            "near" | "sol" | "sui" | "hypercore" | "trx" | "inj" | "ada" | "dot" | "tao"
            | "bsc" | "mon" => id.is_empty(),
            _ => false,
        }
    }
    pub fn stake_in_balance(&self) -> bool {
        matches!(self.slug, "ada" | "dot")
    }

    pub fn stake_with(
        &self,
        owner: &str,
        id: &str,
        snapshot: &Value,
        request: impl Fn(&str, Option<Value>) -> Result<Value>,
    ) -> Result<AtomicAmount> {
        if !self.validate(owner) || !self.valid_stake_id(id) {
            return Err("Invalid staking account or link");
        }
        stake(self, owner, id, snapshot, &request).map(AtomicAmount)
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Client {
    pub fn portfolio_balance(
        &self,
        n: &Network,
        a: &str,
        id: &str,
    ) -> (
        Lookup<AtomicAmount>,
        Result<AtomicAmount>,
        Option<hyperliquid::Balances>,
    ) {
        // Reuse native snapshots instead of submitting the same address twice.
        let snapshot = RefCell::new(Value::Null);
        let balance = n.balance_lookup(a, |url, body| {
            let v = self.request(url, body)?;
            if matches!(n.kind, Tron | Near | Cardano | Spot) {
                snapshot.replace(v.clone());
            }
            Ok(v)
        });
        let snapshot = snapshot.into_inner();
        let hyper = (matches!(n.kind, Spot) && n.validate(a)).then(|| {
            hyperliquid::fetch(&snapshot, a, |body| {
                self.request(&format!("https://{}/info", n.host), Some(body))
            })
        });
        let stake = n.stake_with(a, id, &snapshot, |url, b| self.request(url, b));
        (balance, stake, hyper)
    }
}

fn rpc(request: &Request, host: &str, method: &str, params: Value) -> Result<Value> {
    let mut v = request(
        &format!("https://{host}"),
        Some(json!({"jsonrpc":"2.0","id":1,"method":method,"params":params})),
    )?;
    if v["id"] != 1 || v["jsonrpc"] != "2.0" || !v["error"].is_null() {
        return Err(INVALID);
    }
    v.get_mut("result").map(Value::take).ok_or(INVALID)
}

fn sum(v: &Value, mut parse: impl FnMut(&Value) -> Amount) -> Amount {
    v.as_array()
        .ok_or(INVALID)?
        .iter()
        .try_fold(0u128, |s, r| s.checked_add(parse(r)?).ok_or(INVALID))
}

fn stake(n: &Network, a: &str, id: &str, snapshot: &Value, request: &Request) -> Amount {
    let post = |path: &str, b| request(&format!("https://{}{path}", n.host), Some(b));
    let call = |m: &str, p| rpc(request, n.host, m, p);
    match n.kind {
        Near => {
            if snapshot["account_id"] != a || !snapshot["error"].is_null() {
                return Err(INVALID);
            }
            let args = data_encoding::BASE64.encode(json!({"account_id":a}).to_string().as_bytes());
            let mut seen = BTreeSet::new();
            sum(&snapshot["pools"], |row| {
                let pool = row["pool_id"]
                    .as_str()
                    .filter(|s| n.validate(s))
                    .ok_or(INVALID)?;
                if !seen.insert(pool.to_owned()) || seen.len() > 16 {
                    return Err(INVALID);
                }
                let result = rpc(
                    request,
                    crate::FASTNEAR_RPC,
                    "query",
                    json!({"request_type":"call_function","finality":"final","account_id":pool,"method_name":"get_account_staked_balance","args_base64":args}),
                )?;
                let bytes: Vec<u8> =
                    serde_json::from_value(result["result"].clone()).map_err(|_| INVALID)?;
                uint(&serde_json::from_slice(&bytes).map_err(|_| INVALID)?)
            })
        }
        Spot => decimal(
            &post("/info", json!({"type":"delegatorSummary","user":a}))?["delegated"],
            n.decimals,
        ),
        Inj => {
            let v = request(
                &format!(
                    "https://{}/cosmos/staking/v1beta1/delegations/{a}?pagination.limit=100",
                    n.host
                ),
                None,
            )?;
            if !matches!(v["pagination"].get("next_key"), Some(Value::Null))
                && v["pagination"]["next_key"] != ""
            {
                return Err(INVALID);
            }
            let mut seen = BTreeSet::new();
            sum(&v["delegation_responses"], |r| {
                if r["delegation"]["delegator_address"] != a
                    || r["balance"]["denom"] != "inj"
                    || !seen.insert(
                        r["delegation"]["validator_address"]
                            .as_str()
                            .ok_or(INVALID)?
                            .to_owned(),
                    )
                {
                    return Err(INVALID);
                }
                uint(&r["balance"]["amount"])
            })
        }
        Tron => tron(snapshot, a),
        Cardano => {
            let row = &snapshot[0];
            if row["address"] != a {
                return Err(INVALID);
            }
            // Construct the reward account from the local base address. Enterprise
            // addresses have no stake credential. Preserve key vs script type.
            let (_, bytes) = bech32::decode(a).map_err(|_| INVALID)?;
            if bytes.len() == 29 {
                return Ok(0);
            }
            if bytes.len() != 57 {
                return Err(INVALID);
            }
            let mut reward = [0u8; 29];
            reward[0] = if bytes[0] >> 4 < 2 { 0xe1 } else { 0xf1 };
            reward[1..].copy_from_slice(bytes.get(29..57).ok_or(INVALID)?);
            let key = bech32::encode::<bech32::Bech32>(
                bech32::Hrp::parse("stake").map_err(|_| INVALID)?,
                &reward,
            )
            .map_err(|_| INVALID)?;
            let v = post("/api/v1/account_info", json!({"_stake_addresses":[key]}))?;
            if v.as_array().is_some_and(Vec::is_empty) {
                return Ok(0);
            }
            if v[0]["stake_address"] != key {
                return Err(INVALID);
            }
            match v[0].get("delegated_pool") {
                Some(Value::Null) => Ok(0),
                Some(Value::String(p)) if p.starts_with("pool1") => uint(&row["balance"]),
                _ => Err(INVALID),
            }
        }
        Sui => {
            let v = post(
                "/graphql",
                json!({"query":"query Stakes($a: SuiAddress!) { address(address: $a) { objects(first: 50, filter: {type: \"0x3::staking_pool::StakedSui\"}) { pageInfo { hasNextPage } nodes { contents { json } } } } }","variables":{"a":a}}),
            )?;
            let objects = &v["data"]["address"]["objects"];
            if !v["errors"].is_null() || objects["pageInfo"]["hasNextPage"] != false {
                return Err(INVALID);
            }
            sum(&objects["nodes"], |r| {
                uint(&r["contents"]["json"]["principal"])
            })
        }
        Solana => {
            const PROGRAM: &str = "Stake11111111111111111111111111111111111111";
            let fetch = |host| {
                rpc(
                    request,
                    host,
                    "getProgramAccounts",
                    json!([PROGRAM,{"commitment":"finalized","encoding":"jsonParsed","filters":[{"dataSize":200},{"memcmp":{"offset":44,"bytes":a}}]}]),
                )
            };
            let v = n
                .token_hosts()
                .into_iter()
                .find_map(|host| fetch(host).ok())
                .ok_or(INVALID)?;
            let mut seen = BTreeSet::new();
            sum(&v, |r| {
                let account = &r["account"];
                let parsed = &account["data"]["parsed"];
                let info = &parsed["info"];
                let address = r["pubkey"].as_str().ok_or(INVALID)?;
                if !n.validate(address)
                    || !seen.insert(address.to_owned())
                    || account["owner"] != PROGRAM
                    || info["meta"]["authorized"]["withdrawer"] != a
                {
                    return Err(INVALID);
                }
                let d = &info["stake"]["delegation"];
                match parsed["type"].as_str() {
                    Some("initialized") => Ok(0),
                    Some("delegated")
                        if uint(&d["deactivationEpoch"])? == u128::from(u64::MAX)
                            && address != a =>
                    {
                        uint(&d["stake"])
                    }
                    Some("delegated") => Ok(0),
                    _ => Err(INVALID),
                }
            })
        }
        Dot | Tao => substrate::stake(n, a, request),
        Evm(_) => evm::stake(n, a, id, request),
        Stark => {
            if call("starknet_chainId", json!([]))? != "0x534e5f4d41494e" {
                return Err(INVALID);
            }
            let query = |method: &str, args: Value| {
                let mut selector = sha3::Keccak256::digest(method.as_bytes());
                selector[0] &= 3;
                call(
                    "starknet_call",
                    json!([{"contract_address":id,"entry_point_selector":format!("0x{}",hex::encode(selector)),"calldata":args},"latest"]),
                )
            };
            let params = query("contract_parameters_v1", json!([]))?;
            let token = params[3]
                .as_str()
                .and_then(|s| s.strip_prefix("0x"))
                .ok_or(INVALID)?;
            if !token.trim_start_matches('0').eq_ignore_ascii_case(
                "4718f5a0fc34cc1af16a1cdee98ffb20c31f5cd61d6ab07201858f4287c938d",
            ) {
                return Err(INVALID);
            }
            let v = query("pool_member_info_v1", json!([a]))?;
            hexnum(&v[1])
        }
        Ton => {
            let b = data_encoding::BASE64URL_NOPAD
                .decode(a.replace('+', "-").replace('/', "_").as_bytes())
                .map_err(|_| INVALID)?;
            if b.get(1) != Some(&0) {
                return Err(INVALID);
            }
            let key = BigUint::from_bytes_be(b.get(2..34).ok_or(INVALID)?).to_string();
            let v = post(
                "/api/v2/runGetMethod",
                json!({"address":id,"method":"get_nominator_data","stack":[["num",key]]}),
            )?;
            if v["ok"] != true
                || v["result"]["exit_code"] != 0
                || v["result"]["stack"][0][0] != "num"
            {
                return Err(INVALID);
            }
            hexnum(&v["result"]["stack"][0][1])
        }
        Icp => n.fetch(id, request).map(|x| x.0),
        _ => Err(INVALID),
    }
}

fn tron(v: &Value, a: &str) -> Amount {
    if v["address"] != a {
        return Err(INVALID);
    }
    let optional = |v: &Value, k: &str| v.get(k).map_or(Ok(0), uint);
    let energy = &v["account_resource"];
    let mut total = 0u128;
    for value in [
        v.get("frozenV2").map_or(Ok(0), |r| {
            sum(r, |entry| {
                if entry.is_object() {
                    optional(entry, "amount")
                } else {
                    Err(INVALID)
                }
            })
        }),
        v.get("frozen")
            .map_or(Ok(0), |r| sum(r, |entry| uint(&entry["frozen_balance"]))),
        optional(&energy["frozen_balance_for_energy"], "frozen_balance"),
        optional(v, "delegated_frozen_balance_for_bandwidth"),
        optional(v, "delegated_frozenV2_balance_for_bandwidth"),
        optional(energy, "delegated_frozen_balance_for_energy"),
        optional(energy, "delegated_frozenV2_balance_for_energy"),
    ] {
        total = total.checked_add(value?).ok_or(INVALID)?;
    }
    Ok(total)
}

#[cfg(test)]
mod tests;
