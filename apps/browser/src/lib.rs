#![cfg(any(target_arch = "wasm32", test))]
//! Browser bridge. Only network slugs and untrusted response text cross the API.
//! Provider endpoints, exact values and validation stay in Rust.
use mnyawa_chains::{NETWORKS, Network, Quote, valuation};
use mnyawa_domain::AtomicAmount;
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
fn lookup(n: &Network, v: &Value, price: bool) -> Result<Value> {
    let replies = v["replies"].as_array().ok_or("Missing responses")?;
    if replies.len() > 4 {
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
            Some(code) if code == 429 => Err("Rate limited"),
            _ => Err("Network or browser access failed"),
        }
    };
    let result = if price {
        n.price_with_backup(|url| send(url, None))
            .map(|(q, time)| json!({"units":q.0.to_string(),"time":time,"display":q.display()}))
    } else {
        n.balance_with_backup(address(n, v)?, send)
            .map(|amount| json!({"units":amount.0.to_string(),"time":v["now"]}))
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

fn dispatch(v: &Value) -> Result<Value> {
    #[cfg(target_arch = "wasm32")]
    mnyawa_chains::BROWSER_TIME.set(v["now"].as_u64().ok_or("Missing time")?);
    let op = v["op"].as_str().ok_or("Missing action")?;
    if op == "networks" {
        return Ok(Value::Array(NETWORKS.iter().map(|n|json!({
            "slug":n.slug,"name":n.name,"symbol":n.symbol,"scope":n.scope(),"watch":n.enabled(),
            "balanceHosts":n.balance_hosts(),"priceHosts":n.price_host()
        })).collect()));
    }
    if op == "price" || op == "balance" {
        return lookup(network(v)?, v, op == "price");
    }
    let accounts = v["accounts"].as_array().ok_or("Invalid portfolio")?;
    let mut rows = Vec::new();
    let mut total = num_bigint::BigUint::default();
    let mut priced = 0;
    for a in accounts {
        let n = network(a)?;
        let addr = address(n, a)?;
        let balance = snapshot(&a["balance"])?.map(AtomicAmount);
        let price = snapshot(&a["price"])?.map(Quote);
        let value = balance
            .zip(price.as_ref())
            .map(|(b, q)| valuation(b, n.decimals, q));
        // Sum displayed cents so the total agrees with the visible line items.
        if let Some(dollars) = &value {
            total += dollars
                .replace('.', "")
                .parse::<num_bigint::BigUint>()
                .map_err(|_| "Invalid USD amount")?;
            priced += 1;
        }
        rows.push(json!({"network":n.slug,"address":addr,"balance":balance.map(|b|b.display_units(n.decimals)),
            "price":price.map(|q|q.display()),"value":value}));
    }
    match op {
        "portfolio" => {
            let mut dollars = format!("{total:03}");
            dollars.insert(dollars.len() - 2, '.');
            Ok(json!({"rows":rows,"total":(priced>0).then_some(dollars),"priced":priced}))
        }
        "review" => {
            let n = network(v)?;
            let addr = address(n, v)?;
            if rows.iter().any(|a| {
                a["network"] == n.slug
                    && n.same_address(a["address"].as_str().unwrap_or_default(), addr)
            }) {
                return Err("Already watching this address on this network.");
            }
            Ok(json!({"network":n.slug,"address":addr}))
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
