//! Saved HyperCore accounts reconcile Spot and Earn independently on refresh.
use super::*;
use mnyawa_chains::hyperliquid::{self, HYPE_INDEX};

pub fn identifier(id: &Value) -> Result<String> {
    let invalid = "Invalid Hyperliquid position";
    let id = id.as_str().ok_or(invalid)?;
    let (kind, index) = id.split_once(':').ok_or(invalid)?;
    let number = index.parse::<u32>().map_err(|_| invalid)?;
    if !matches!(kind, "spot" | "earn")
        || number.to_string() != index
        || (kind == "spot" && number == HYPE_INDEX)
    {
        return Err(invalid);
    }
    Ok(id.to_string())
}

pub fn validate(t: &Value, p: &mut Position) -> Result<()> {
    let earn = t["id"].as_str().is_some_and(|id| id.starts_with("earn:"));
    p.included = t["included"].as_bool().ok_or("Invalid inclusion flag")?;
    if p.decimals > 38
        || p.units.as_ref().is_none_or(|u| u.bits() == 0)
        || (!earn && (p.included || t["symbol"] == "HYPE"))
    {
        return Err("Invalid Hyperliquid position");
    }
    // HyperCore reports a previous-day mark without a separate quote timestamp.
    p.previous = match &t["price"]["previousDay"] {
        Value::Null => None,
        Value::String(s) => Some(s.parse().map_err(|_| "Invalid previous mark")?),
        _ => return Err("Invalid previous mark"),
    };
    Ok(())
}

pub fn lookup(
    n: &Network,
    v: &Value,
    send: impl Fn(&str, Option<Value>) -> Result<Value>,
) -> Result<Value> {
    let old = tokens::saved(n, v)?;
    for row in old {
        tokens::position(n, row)?;
    }
    let (balance, positions) = hyperliquid::lookup(n, address(n, v)?, send)?;
    let missing_spot = positions.spot.is_err();
    let mut tokens = vec![];
    let mut failures = vec![];
    let mut stale_prices = vec![];
    let now = &v["now"];
    for (prefix, result) in [("spot:", positions.spot), ("earn:", positions.earn)] {
        let Ok(rows) = result else {
            failures.push(prefix.trim_end_matches(':'));
            for previous in old
                .iter()
                .filter(|t| t["id"].as_str().is_some_and(|id| id.starts_with(prefix)))
            {
                let mut cached = previous.clone();
                if let Some(price) = cached["price"].as_object_mut() {
                    price.remove("previousDay");
                }
                tokens.push(cached);
            }
            continue;
        };
        for row in rows {
            let id = format!("{prefix}{}", row.index);
            let prior = old.iter().find(|t| t["id"] == id);
            // If Spot is stale, keep the last verified overlap with Earn.
            let included =
                row.included || (missing_spot && prior.is_some_and(|t| t["included"] == true));
            let price = if let Some(price) = row.price {
                json!({"units":price.0.to_string(),"time":now,"previousDay":row.previous.map(|p|p.0.to_string())})
            } else {
                let mut cached = prior
                    .filter(|t| t["symbol"] == row.symbol)
                    .map(|t| t["price"].clone())
                    .unwrap_or_default();
                if let Some(price) = cached.as_object_mut() {
                    stale_prices.push(id.clone());
                    price.remove("previousDay");
                }
                cached
            };
            tokens.push(
                json!({"id":id,"symbol":row.symbol,"decimals":row.decimals,"included":included,
                "balance":{"units":row.units.to_string(),"time":now},"price":price}),
            );
        }
    }
    Ok(
        json!({"balance":balance.ok().map(|b|json!({"units":b.0.to_string(),"time":now})), "tokens":tokens,"failures":failures,"stalePrices":stale_prices}),
    )
}
