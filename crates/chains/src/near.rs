//! Explicit lookup of named accounts controlled by a derived NEAR key.
use super::{FASTNEAR_API, FASTNEAR_RPC, Kind, Lookup, Network};
use mnyawa_domain::AtomicAmount;
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub const NAME_LIMIT: usize = 8;
const INVALID: &str = "Invalid NEAR key lookup";
type Result<T> = std::result::Result<T, &'static str>;

#[derive(Default)]
pub struct Names {
    pub balances: Vec<(String, Lookup<AtomicAmount>)>,
    pub incomplete: bool,
}

pub fn implicit(id: &str) -> bool {
    id.len() == 64
        && id
            .bytes()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
}

fn named(n: &Network, id: &str) -> bool {
    n.validate(id)
        && !implicit(id)
        && !((id.len() == 42 && id.starts_with("0x"))
            || (id.len() == 54 && (id.starts_with("0s") || id.starts_with("0u"))))
}

#[cfg(not(target_arch = "wasm32"))]
impl super::Client {
    pub fn near_names(&self, n: &Network, id: &str, cancelled: impl Fn() -> bool) -> Result<Names> {
        lookup(n, id, |url, body| self.request(url, body), cancelled)
    }
}

pub fn lookup(
    n: &Network,
    id: &str,
    request: impl Fn(&str, Option<Value>) -> Result<Value>,
    cancelled: impl Fn() -> bool,
) -> Result<Names> {
    if !matches!(n.kind, Kind::Near) || !implicit(id) || cancelled() {
        return Err(INVALID);
    }
    let key = format!(
        "ed25519:{}",
        bs58::encode(hex::decode(id).map_err(|_| INVALID)?).into_string()
    );
    let response = request(&format!("https://{FASTNEAR_API}/v0/public_key/{key}"), None)?;
    if response["public_key"] != key {
        return Err(INVALID);
    }
    let ids = response["account_ids"].as_array().ok_or(INVALID)?;
    let mut seen = BTreeSet::new();
    let mut names = Names::default();
    for value in ids {
        let Some(name) = value.as_str() else {
            names.incomplete = true;
            continue;
        };
        if name == id || seen.contains(name) {
            continue;
        }
        if !named(n, name) {
            names.incomplete = true;
            continue;
        }
        if seen.len() >= NAME_LIMIT || cancelled() {
            names.incomplete = true;
            break;
        }
        seen.insert(name);
        let body = json!({"jsonrpc":"2.0","id":1,"method":"query","params":{
            "request_type":"view_access_key","finality":"final","account_id":name,"public_key":key
        }});
        let verified = request(&format!("https://{FASTNEAR_RPC}"), Some(body)).is_ok_and(|v| {
            v["id"] == 1
                && v["jsonrpc"] == "2.0"
                && v["error"].is_null()
                && v["result"]["permission"] == "FullAccess"
                && v["result"]["nonce"].as_u64().is_some()
        });
        if !verified {
            names.incomplete = true;
            continue;
        }
        if cancelled() {
            break;
        }
        names
            .balances
            .push((name.into(), n.balance_lookup(name, &request)));
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    #[test]
    fn linked_names_need_final_full_access() {
        let n = crate::NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        let id = "07".repeat(32);
        let calls = Cell::new(0);
        let request = |url: &str, body: Option<Value>| {
            calls.set(calls.get() + 1);
            let Some(body) = body else {
                if url == "https://api.fastnear.com/v1/account/ok.near/full" {
                    return Ok(json!({"account_id":"ok.near","state":{"balance":"17"}}));
                }
                let key = url
                    .strip_prefix("https://api.fastnear.com/v0/public_key/")
                    .unwrap();
                let ids = [
                    &id,
                    "bad/name",
                    "bad--name",
                    "limited.near",
                    "ok.near",
                    "ok.near",
                ];
                return Ok(json!({"public_key": key, "account_ids": ids}));
            };
            assert_eq!(url, "https://free.rpc.fastnear.com");
            let params = &body["params"];
            assert_eq!(params["finality"], "final");
            assert_eq!(params["request_type"], "view_access_key");
            let result = if params["account_id"] == "ok.near" {
                json!({"permission":"FullAccess","nonce":1})
            } else {
                json!({"permission":{"FunctionCall":{}},"nonce":1})
            };
            Ok(json!({"id":1,"jsonrpc":"2.0","result":result}))
        };
        let names = lookup(n, &id, request, || false).unwrap();
        assert_eq!(calls.get(), 4);
        assert!(names.incomplete);
        assert_eq!(names.balances.len(), 1);
        assert_eq!(names.balances[0].1.result, Ok(AtomicAmount(17)));
        assert!(
            lookup(
                n,
                &id,
                |_, _| Ok(json!({"public_key":"wrong","account_ids":[]})),
                || false
            )
            .is_err()
        );
        assert!(lookup(n, "fixture.near", |_, _| panic!(), || false).is_err());
    }

    #[test]
    fn name_verification_has_a_hard_limit_even_when_rpc_fails() {
        let n = crate::NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        let calls = Cell::new(0);
        let request = |url: &str, body: Option<Value>| {
            if body.is_some() {
                calls.set(calls.get() + 1);
                return Err("unavailable");
            }
            let key = url.rsplit('/').next().unwrap();
            let ids: Vec<_> = (0..20).map(|i| format!("fixture{i}.near")).collect();
            Ok(json!({"public_key": key, "account_ids": ids}))
        };
        let names = lookup(n, &"07".repeat(32), request, || false).unwrap();
        assert!(names.incomplete && names.balances.is_empty());
        assert_eq!(calls.get(), NAME_LIMIT);
    }
}
