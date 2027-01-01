#![cfg(any(target_arch = "wasm32", test))]
//! Watch-only browser bridge for profile edits and provider requests.
//! Provider endpoints, exact values and validation stay in Rust.
mod hyper;
mod profile;
mod staking;
mod tokens;
use mnyawa_chains::BigUint;
use mnyawa_chains::{
    MarketChange, NETWORKS, Network, Quote, near, total_usd, usd_balance, usd_order,
};
use mnyawa_domain::{MAIN, WATCH_ONLY, compact_balance, valid_name};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};

type Result<T> = std::result::Result<T, &'static str>;

fn network(v: &Value) -> Result<&'static Network> {
    NETWORKS
        .iter()
        .find(|n| v["network"] == n.slug)
        .ok_or("Unknown network")
}
fn address<'a>(n: &Network, v: &'a Value) -> Result<&'a str> {
    v["address"]
        .as_str()
        .filter(|s| n.validate(s))
        .ok_or("Check the public address and selected network.")
}

// The native adapters use synchronous callbacks. Replay completed responses in
// order, returning just the first outstanding request for the browser to fetch.
// This preserves the chain ID check before any address is sent.
fn lookup(n: &Network, v: &Value, op: &str) -> Result<Value> {
    let replies = v["replies"].as_array().ok_or("Missing responses")?;
    let limit = if op == "holdings" {
        // Up to four balance calls and eighteen staking calls (Monad).
        22
    } else if op == "token" {
        10
    } else if op == "names" {
        1 + 3 * near::NAME_LIMIT
    } else {
        4
    };
    if replies.len() > limit {
        return Err("Too many requests");
    }
    let next = RefCell::new(None);
    let index = Cell::new(0);
    let send = |url: &str, body: Option<Value>| {
        let i = index.get();
        index.set(i + 1);
        match replies.get(i) {
            None => {
                next.borrow_mut()
                    .get_or_insert_with(|| json!({"url":url,"body":body}));
                Err("Waiting")
            }
            Some(Value::String(text)) if text.len() <= 1_048_576 => {
                serde_json::from_str(text).map_err(|_| "Invalid response")
            }
            Some(code) if code == 408 => Err("Provider timed out"),
            Some(code) if code == 413 => Err("Provider response too large"),
            Some(code) if code == 403 => Err("Provider refused the request"),
            Some(code) if code == 429 => Err("Rate limited"),
            _ => Err("Network or browser access failed"),
        }
    };
    let result = match op {
        "holdings" => staking::lookup(n, v, send),
        "hyper" => hyper::lookup(n, v, send),
        "token" => tokens::lookup(n, v, send),
        "names" => near::lookup(n, address(n, v)?, send, || next.borrow().is_some()).map(|names| {
            let mut incomplete = names.incomplete;
            let mut matches = vec![];
            for (id, reading) in names.balances {
                match reading.result {
                    Ok(amount) if amount.0 > 0 => {
                        let balance = json!({"units":amount.0.to_string(),"time":v["now"]});
                        matches.push(json!({"address":id,"balance":balance}));
                    }
                    Err(_) => incomplete = true,
                    _ => {}
                }
            }
            json!({"matches": matches, "incomplete": incomplete})
        }),
        "previous" => {
            let time = v["time"].as_u64().ok_or("Missing quote time")?;
            n.previous_price(time, v["backup"] == true, |url| send(url, None))
                .map(|(q, time)| json!({"units":q.0.to_string(),"time":time}))
        }
        "price" => {
            let lookup = n.price_lookup(|url| send(url, None));
            lookup.result.map(|(q, time)| {
                json!({"units":q.0.to_string(),"time":time,"display":q.display(),"backup":lookup.used_backup})
            })
        }
        _ => {
            let lookup = n.balance_lookup(address(n, v)?, send);
            lookup.result.map(|amount| {
                json!({"units":amount.0.to_string(),"time":v["now"],"backup":lookup.used_backup})
            })
        }
    };
    if let Some(request) = next.into_inner() {
        return Ok(json!({"request":request}));
    }
    result
}

fn snapshot(v: &Value) -> Result<Option<u128>> {
    if v.is_null() {
        return Ok(None);
    }
    let units = v["units"].as_str().and_then(|s| s.parse::<u128>().ok());
    if units.is_none() || v["time"].as_u64().is_none() {
        return Err("Invalid saved reading");
    }
    Ok(units)
}

fn name(v: &Value) -> Result<&str> {
    v.as_str().filter(|s| valid_name(s)).ok_or(
        "Use 1–18 letters, numbers, spaces, dots, hyphens or underscores without outer spaces.",
    )
}

fn location(v: &Value) -> Result<(&str, &str)> {
    if v.get("group").is_none() && v.get("wallet").is_none() {
        return Ok((MAIN, WATCH_ONLY));
    }
    Ok((name(&v["group"])?, name(&v["wallet"])?))
}

struct Position {
    units: Option<BigUint>,
    decimals: u8,
    price: Option<u128>,
    previous: Option<u128>,
    included: bool,
}

impl Position {
    fn new(units: Option<BigUint>, decimals: u8, p: &Value) -> Result<Self> {
        let price = snapshot(p)?;
        let previous = snapshot(&p["previous"])?.filter(|_| {
            p["time"]
                .as_u64()
                .and_then(|t| t.checked_sub(86400))
                .is_some_and(|target| {
                    target.abs_diff(p["previous"]["time"].as_u64().unwrap_or_default()) <= 1800
                })
        });
        Ok(Self {
            units,
            decimals,
            price,
            previous,
            included: false,
        })
    }
    fn counted(&self) -> Option<(BigUint, u8, Quote)> {
        if self.included { None } else { self.holding() }
    }
    fn holding(&self) -> Option<(BigUint, u8, Quote)> {
        Some((self.units.clone()?, self.decimals, Quote(self.price?)))
    }
    fn movement(&self) -> Option<(BigUint, u8, Quote, Quote)> {
        let (amount, d, q) = self.holding()?;
        let p = self
            .previous
            .or_else(|| (amount.bits() == 0).then_some(q.0))?;
        Some((amount, d, q, Quote(p)))
    }
    fn row(&self) -> Value {
        let d = usize::from(self.decimals);
        let balance = self.units.as_ref().map(|b| {
            let mut digits = format!("{b:0width$}", width = d + 1);
            if d > 0 {
                digits.insert(digits.len() - d, '.');
            }
            digits
        });
        let change = self.price.zip(self.previous).and_then(|(q, p)| {
            if self.units.as_ref().is_some_and(|a| a.bits() > 0) {
                MarketChange::holdings(self.movement().into_iter())
            } else {
                MarketChange::price(Quote(q), Quote(p))
            }
        });
        let change_usd = change.as_ref().and_then(|c| {
            if self.units.as_ref().is_some_and(|a| a.bits() == 0) {
                Some("$0.00")
            } else {
                c.usd.as_deref()
            }
        });
        json!({"compact":balance.as_deref().map(compact_balance),"balance":balance,
            "change":change.as_ref().map(|c| &c.percent),"changeUsd":change_usd,
            "price":self.price.map(|q| Quote(q).unit_price()),
            "value":self.holding().map(|(b,d,q)|usd_balance(b,d,&q))})
    }
}

fn account_address<'a>(n: &Network, a: &'a Value) -> Result<&'a str> {
    if n.slug != "xmr" {
        return address(n, a);
    }
    use monero_address::{AddressType, MoneroAddress, Network as Chain};
    let raw = a["address"].as_str().ok_or("Missing Monero address")?;
    if raw.len() != 95
        || a["path"] != mnyawa_chains::MONERO_PATH
        || !MoneroAddress::from_str(Chain::Mainnet, raw)
            .is_ok_and(|m| matches!(m.kind(), AddressType::Legacy) && m.to_string() == raw)
        || snapshot(&a["balance"])?.is_some_and(|v| v > u128::from(u64::MAX))
    {
        return Err("Invalid saved Monero account.");
    }
    Ok(raw)
}

fn receive_qr(account: &Value) -> Result<Value> {
    use std::fmt::Write;
    let address = account_address(network(account)?, account)?;
    let qr = qrcode::QrCode::with_error_correction_level(address.as_bytes(), qrcode::EcLevel::H)
        .map_err(|_| "QR code unavailable.")?;
    let width = qr.width();
    // Use the largest centered odd square up to 28% wide that avoids functional modules.
    let center = width / 2;
    let logo = (3..width * 28 / 100 + 1).step_by(2).rev().find(|&size| {
        let span = center - size / 2..=center + size / 2;
        span.clone()
            .all(|y| span.clone().all(|x| !qr.is_functional(x, y)))
    });
    let mut path = String::new();
    for y in 0..width {
        for x in 0..width {
            if qr[(x, y)] == qrcode::Color::Dark {
                write!(path, "M{x} {y}h1v1h-1z").unwrap();
            }
        }
    }
    Ok(json!({"width":width,"path":path,"logo":logo}))
}

fn dispatch(v: &Value) -> Result<Value> {
    #[cfg(target_arch = "wasm32")]
    mnyawa_chains::BROWSER_TIME.set(v["now"].as_u64().ok_or("Missing time")?);
    let op = v["op"].as_str().ok_or("Missing action")?;
    if op == "networks" {
        return Ok(Value::Array(NETWORKS.iter().map(|n|json!({
            "scanNode":(n.slug=="xmr").then_some(mnyawa_chains::MONERO_NODE),
            "slug":n.slug,"name":n.name,"symbol":n.symbol,"scope":if n.slug=="xmr" {"Manual scan · Cake Wallet BIP39 primary address"} else if n.slug=="hypercore" {"Spot HYPE, Spot tokens and Earn supplies"} else {n.scope()},"watch":n.enabled(),"kind":n.account_type(),
            "staking":staking::providers(n),"stakeLink":n.stake_link().map(|(label,_)|label),
            "tokens":n.supports_tokens(),"tokenProviders":n.token_hosts(),
            "market":n.market_id(),"balanceHosts":n.balance_hosts(),"priceHosts":n.price_host(),
            "balanceProviders":n.balance_providers(),"priceProviders":n.price_providers()
        })).collect()));
    }
    if op == "receiveQr" {
        return receive_qr(v);
    }
    if op == "stakeLink" {
        return staking::link(v);
    }
    if op == "editToken" {
        return tokens::edit(v);
    }
    if matches!(
        op,
        "holdings" | "hyper" | "token" | "price" | "balance" | "previous" | "names"
    ) {
        return lookup(network(v)?, v, op);
    }
    let accounts = v["accounts"].as_array().ok_or("Invalid portfolio")?;
    let mut rows = Vec::new();
    let mut holdings = Vec::new();
    let mut changes = Vec::new();
    let mut groups = std::collections::BTreeMap::<usize, Vec<usize>>::new();
    let mut near_groups = std::collections::BTreeMap::new();
    let mut order = vec![];
    let mut count = 0;
    let mut evm = std::collections::BTreeMap::new();
    let mut records = Vec::new();
    for (i, a) in accounts.iter().enumerate() {
        let n = network(a)?;
        let addr = account_address(n, a)?;
        let (group, wallet) = location(a)?;
        let account = if n.is_evm() {
            *evm.entry((group, wallet, addr.to_ascii_lowercase()))
                .or_insert(i)
        } else {
            i
        };
        let native = Position::new(
            snapshot(&a["balance"])?.map(BigUint::from),
            n.decimals,
            &a["price"],
        )?;
        let tokens = tokens::saved(n, a)?;
        let mut positions = vec![native];
        for t in tokens {
            positions.push(tokens::position(n, t)?);
        }
        let stake = staking::position(n, a)?;
        if let Some(position) = stake {
            positions.push(position);
        }
        if op == "portfolio"
            && (v.get("group").is_none() || (v["group"] == group && v["wallet"] == wallet))
        {
            count += positions.iter().filter(|p| !p.included).count();
            let key = if n.slug == "near" {
                *near_groups.entry((group, wallet)).or_insert(i)
            } else {
                account
            };
            groups.entry(key).or_default().push(i);
            holdings.extend(positions.iter().filter_map(Position::counted));
            changes.extend(
                positions
                    .iter()
                    .filter(|p| !p.included)
                    .filter_map(Position::movement),
            );
        }
        let mut row = json!({"network":n.slug,"group":group,"wallet":wallet,"account":account,
            "implicit":n.slug=="near" && near::implicit(addr)});
        if op == "portfolio" {
            if let Some(path) = a["path"].as_str().filter(|s| !s.is_empty()) {
                // TON and Starknet save the wallet template after the derivation path.
                if matches!(n.slug, "ton" | "strk")
                    && let Some((base, label)) = path.split_once(' ')
                {
                    row["derivationPath"] = json!(base);
                    row["contract"] = json!(label);
                } else {
                    row["derivationPath"] = json!(path);
                }
            }
            let mut native = positions[0].row();
            row.as_object_mut()
                .unwrap()
                .append(native.as_object_mut().unwrap());
            if let Some(p) = positions.get(tokens.len() + 1) {
                row["stake"] = p.row();
                row["stake"]["included"] = json!(n.stake_in_balance());
            }
            row["subtotal"] = json!(total_usd(positions.iter().filter_map(Position::counted)));
            row["tokens"] = Value::Array(
                tokens
                    .iter()
                    .zip(&positions[1..])
                    .map(|(t, p)| {
                        let mut r = p.row();
                        r["id"] = t["id"].clone();
                        r["symbol"] = t["symbol"].clone();
                        if n.slug == "hypercore" {
                            r["kind"] =
                                json!(
                                    if t["id"].as_str().unwrap_or_default().starts_with("spot:") {
                                        "Spot"
                                    } else {
                                        "Earn"
                                    }
                                );
                            r["included"] = json!(p.included);
                        }
                        r
                    })
                    .collect(),
            );
        }
        rows.push(row);
        order.push(positions);
        if matches!(op, "profile" | "load" | "rename" | "remove") {
            let mut record = a.clone();
            record["group"] = json!(group);
            record["wallet"] = json!(wallet);
            records.push(record);
        }
    }
    match op {
        "profile" => profile::update(v, records),
        "load" => Ok(Value::Array(records)),
        "portfolio" => {
            let priced = holdings.len();
            let change = if changes.len() == count {
                MarketChange::holdings(changes.into_iter())
                    .map(|c| json!({"usd":c.usd,"percent":c.percent}))
            } else {
                None
            };
            let entry = |&i: &usize| order[i].iter().filter_map(Position::counted);
            let mut sections: Vec<_> = groups.into_values().collect();
            sections
                .sort_by_cached_key(|ids| std::cmp::Reverse(usd_order(ids.iter().flat_map(entry))));
            for ids in &mut sections {
                ids.sort_by_cached_key(|i| std::cmp::Reverse(usd_order(entry(i))));
            }
            let subtotals: Vec<_> = sections
                .iter()
                .map(|ids| total_usd(ids.iter().flat_map(entry)))
                .collect();
            Ok(json!({
                "rows":rows, "sections":sections, "subtotals":subtotals,
                "change":change, "total":total_usd(holdings.into_iter()), "priced":priced,"count":count
            }))
        }
        "rename" => {
            let old = name(&v["group"])?;
            let new = name(&v["newGroup"])?;
            if !records.iter().any(|a| a["group"] == old) {
                return Err("Unknown group.");
            }
            if new != old && records.iter().any(|a| a["group"] == new) {
                return Err("Group already exists. Choose another name.");
            }
            for a in &mut records {
                if a["group"] == old {
                    a["group"] = json!(new);
                }
            }
            Ok(Value::Array(records))
        }
        "remove" => {
            let index = v["index"]
                .as_u64()
                .and_then(|i| usize::try_from(i).ok())
                .ok_or("Unknown account")?;
            let key = &rows.get(index).ok_or("Unknown account")?["account"];
            Ok(Value::Array(
                records
                    .into_iter()
                    .zip(&rows)
                    .filter_map(|(a, r)| (&r["account"] != key).then_some(a))
                    .collect(),
            ))
        }
        "review" | "scanAccount" => {
            let n = network(v)?;
            let addr = address(n, v)?;
            let (group, wallet) = location(v)?;
            if v["creating"] == true
                && rows
                    .iter()
                    .any(|r| r["group"] == group && r["wallet"] == wallet)
            {
                return Err("Wallet already exists. Add an account from that wallet instead.");
            }
            if accounts.iter().any(|a| {
                a["network"] == n.slug
                    && n.same_address(a["address"].as_str().unwrap_or_default(), addr)
            }) {
                if op == "scanAccount" {
                    return Ok(json!({"duplicate":true}));
                }
                return Err("Already watching this address on this network.");
            }
            Ok(json!({"network":n.slug,"address":addr,"group":group,"wallet":wallet}))
        }
        _ => Err("Unknown action"),
    }
}

// The JS host copies UTF-8 into a Rust-owned allocation before calling dispatch.
// No pointer supplied by JavaScript is ever dereferenced by Rust.
#[cfg(target_arch = "wasm32")]
mod abi {
    use super::*;
    thread_local! {static BUFFER:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};}

    // SAFETY: these three names are unique exports of this standalone module.
    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    pub extern "C" fn mnyawa_input(size: usize) -> *mut u8 {
        BUFFER.with_borrow_mut(|b| {
            b.resize(size, 0);
            b.as_mut_ptr()
        })
    }
    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    pub extern "C" fn mnyawa_dispatch() -> usize {
        BUFFER.with_borrow_mut(|b| {
            let result = serde_json::from_slice(b)
                .map_err(|_| "Invalid request")
                .and_then(|v| dispatch(&v));
            *b =
                serde_json::to_vec(&result.unwrap_or_else(|error| json!({"error":error}))).unwrap();
            b.len()
        })
    }
    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    pub extern "C" fn mnyawa_output() -> *const u8 {
        BUFFER.with_borrow(|b| b.as_ptr())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn browser_identity_and_chain_check() {
        let a = format!("0x{}", "ab".repeat(20));
        let mut v = json!({"op":"review","network":"base","address":a,"accounts":[]});
        let account = dispatch(&v).unwrap();
        v["accounts"] = json!([account]);
        assert!(dispatch(&v).is_err());
        v["network"] = json!("eth");
        assert!(dispatch(&v).is_ok());
        v["op"] = json!("balance");
        v["replies"] = json!([]);
        assert_eq!(
            dispatch(&v).unwrap()["request"]["body"]["method"],
            "eth_chainId"
        );
        v["replies"] = json!([r#"{"jsonrpc":"2.0","id":1,"result":"0x38"}"#]);
        assert_eq!(dispatch(&v), Err("Wrong network"));
    }
}
