use super::*;
use mnyawa_chains::token::valid_symbol;
use std::collections::BTreeSet;

fn identifier(n: &Network, id: &Value) -> Result<String> {
    if n.slug == "hypercore" {
        return hyper::identifier(id);
    }
    if !n.supports_tokens() {
        return Err("This network does not support browser tokens.");
    }
    n.token_id(id.as_str().unwrap_or_default())
}

pub fn position(n: &Network, t: &Value) -> Result<Position> {
    let invalid = "Invalid saved token.";
    if t["id"] != identifier(n, &t["id"])? || !t["symbol"].as_str().is_some_and(valid_symbol) {
        return Err(invalid);
    }
    let decimals = t["decimals"]
        .as_u64()
        .and_then(|d| u8::try_from(d).ok())
        .ok_or(invalid)?;
    if n.slug == "sol" && t.get("balance") == Some(&Value::Null) {
        return Position::new(None, decimals, &t["price"]);
    }
    t["balance"]["time"].as_u64().ok_or(invalid)?;
    let digits = t["balance"]["units"]
        .as_str()
        .filter(|s| s.len() <= 78)
        .ok_or(invalid)?;
    let bits = match n.slug {
        "sol" => 64,
        "near" | "hypercore" => 128,
        _ => 256,
    };
    let units = digits
        .parse::<BigUint>()
        .ok()
        .filter(|a| a.bits() <= bits && a.to_string() == digits)
        .ok_or(invalid)?;
    let mut position = Position::new(Some(units), decimals, &t["price"])?;
    if n.slug == "hypercore" {
        hyper::validate(t, &mut position)?;
    }
    Ok(position)
}

pub fn saved<'a>(n: &Network, account: &'a Value) -> Result<&'a [Value]> {
    if account
        .get("tokensCollapsed")
        .is_some_and(|x| !x.is_boolean())
    {
        return Err("Invalid token visibility.");
    }
    let Some(value) = account.get("tokens") else {
        return Ok(&[]);
    };
    let list = value.as_array().ok_or("Invalid token list.")?;
    let mut seen = BTreeSet::new();
    for t in list {
        if !seen.insert(identifier(n, &t["id"])?) {
            return Err("Token already tracked.");
        }
    }
    Ok(list)
}

pub fn edit(v: &Value) -> Result<Value> {
    let mut a = v["account"].clone();
    let n = network(&a)?;
    address(n, &a)?;
    if !n.supports_tokens() {
        return Err("Automatic positions cannot be edited.");
    }
    let mut list = saved(n, &a)?.to_vec();
    match v["action"].as_str() {
        Some("add") => {
            let t = &v["token"];
            if !t["symbol"].as_str().is_some_and(valid_symbol) {
                return Err("Use 1–16 letters, digits or . _ - $. Include a letter or digit.");
            }
            position(n, t)?;
            if list.iter().any(|other| other["id"] == t["id"]) {
                return Err("Token already tracked.");
            }
            list.push(t.clone());
            a["tokensCollapsed"] = json!(false);
        }
        Some("refresh") | Some("remove") => {
            let id = identifier(n, &v["id"])?;
            let i = list
                .iter()
                .position(|t| t["id"] == id)
                .ok_or("Unknown token.")?;
            if v["action"] == "remove" {
                list.remove(i);
            } else {
                let t = &v["token"];
                position(n, t)?;
                if t["id"] != id
                    || t["decimals"] != list[i]["decimals"]
                    || t["symbol"] != list[i]["symbol"]
                {
                    return Err("Token changed.");
                }
                list[i] = t.clone();
            }
        }
        _ => return Err("Unknown token action."),
    }
    a["tokens"] = Value::Array(list);
    Ok(a)
}

pub fn lookup(
    n: &Network,
    v: &Value,
    send: impl Fn(&str, Option<Value>) -> Result<Value>,
) -> Result<Value> {
    let id = identifier(n, &v["id"])?;
    let old = &v["token"];
    let preview = old.is_null();
    if !preview {
        position(n, old)?;
        if old["id"] != id {
            return Err("Token changed.");
        }
    }
    let owner_lookup = Cell::new(false);
    let result = n.token_with(address(n, v)?, &id, preview, |url, body| {
        if let Some(request) = &body {
            owner_lookup.set(matches!(
                request["method"].as_str(),
                Some("getTokenAccountsByOwner" | "getProgramAccounts")
            ));
        }
        send(url, body)
    });
    let error = match &result {
        Err(error) => Some(*error),
        Ok(readings) => readings.balance.result.as_ref().err().copied(),
    };
    let mut failure = None;
    if n.slug == "sol"
        && let Some(error) = error
        && matches!(
            error,
            "Network or browser access failed"
                | "Token RPC lookup failed"
                | "Provider refused the request"
                | "Rate limited"
                | "Provider timed out"
                | "Provider response too large"
        )
    {
        let detail = if owner_lookup.get() {
            "read token accounts for this mint"
        } else {
            "load the mint"
        };
        let reason = if error == "Provider refused the request" {
            "HTTP 403 · Access denied"
        } else {
            error
        };
        let message = format!("Solana providers could not {detail}. {reason}.");
        if preview && result.is_err() {
            return Ok(json!({"splFailure":message}));
        }
        failure = Some(message);
    }
    let readings = result?;
    let mut t = old.clone();
    let balance_failed = readings.balance.result.is_err();
    let mut missing_symbol = false;
    if preview && balance_failed {
        missing_symbol = readings.symbol.is_none();
        let decimals = readings.mint_decimals.ok_or("Missing mint details")?;
        t = json!({"id":id,"symbol":readings.symbol.as_deref().unwrap_or("Token"),"decimals":decimals,"balance":null});
    }
    if let Ok(b) = readings.balance.result {
        if preview {
            let symbol = b.symbol.or(readings.symbol);
            missing_symbol = symbol.is_none();
            let symbol = symbol.unwrap_or_else(|| "Token".into());
            t = json!({"id":id,"symbol":symbol,"decimals":b.decimals});
        } else if old["decimals"] != b.decimals {
            return Err("Token decimals changed. Check the token before adding it again.");
        }
        t["balance"] = json!({"units":b.units.to_string(),"time":v["now"]});
    }
    let price_failed = readings.price.is_err();
    if let Ok((q, time)) = readings.price {
        t["price"] = json!({"units":q.0.to_string(),"time":time,
            "previous":readings.previous.map(|(p,ts)|json!({"units":p.0.to_string(),"time":ts}))});
    }
    let row = position(n, &t)?.row();
    Ok(
        json!({"missingSymbol":missing_symbol,"token":t,"row":row,"balanceFailed":balance_failed,"priceFailed":price_failed,"splFailure":failure}),
    )
}
