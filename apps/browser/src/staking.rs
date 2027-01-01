//! Native staking shares the account refresh and the native unit price.
use super::*;

pub fn providers(n: &Network) -> Vec<&'static str> {
    if let Some((_, host)) = n.stake_link() {
        return vec![host];
    }
    if !n.valid_stake_id("") {
        return vec![];
    }
    match n.slug {
        "near" => vec![n.host, mnyawa_chains::FASTNEAR_RPC],
        "sol" => n.token_hosts(),
        _ => vec![n.host],
    }
}

pub fn link(v: &Value) -> Result<Value> {
    let mut account = v["account"].clone();
    let n = network(&account)?;
    address(n, &account)?;
    let id = v["id"].as_str().ok_or("Missing staking ID")?.trim();
    if n.stake_link().is_none() || (!id.is_empty() && !n.valid_stake_id(id)) {
        return Err("Check the staking ID for this network.");
    }
    if id.is_empty() {
        account
            .as_object_mut()
            .ok_or("Invalid account")?
            .remove("stake");
    } else if account["stake"]["id"] != id {
        account["stake"] = json!({"id":id});
    }
    Ok(account)
}

pub fn position(n: &Network, a: &Value) -> Result<Option<Position>> {
    let stake = &a["stake"];
    if stake.is_null() {
        return Ok(None);
    }
    let id = stake["id"]
        .as_str()
        .filter(|id| n.valid_stake_id(id))
        .ok_or("Invalid staking ID")?;
    if stake["balance"].is_null() && !id.is_empty() {
        return Ok(None);
    }
    let units = snapshot(&stake["balance"])?.ok_or("Invalid staking balance")?;
    if units == 0 {
        return Ok(None);
    }
    let mut position = Position::new(Some(units.into()), n.decimals, &a["price"])?;
    position.included = n.stake_in_balance();
    Ok(Some(position))
}

pub fn lookup(
    n: &Network,
    v: &Value,
    send: impl Fn(&str, Option<Value>) -> Result<Value>,
) -> Result<Value> {
    let owner = address(n, v)?;
    let id = v["stakeId"].as_str().unwrap_or_default();
    let snapshot = RefCell::new(Value::Null);
    let mut result = if n.slug == "hypercore" {
        hyper::lookup(n, v, &send)?
    } else {
        let balance = n.balance_lookup(owner, |url, body| {
            let value = send(url, body)?;
            if matches!(n.slug, "near" | "trx" | "ada") {
                snapshot.replace(value.clone());
            }
            Ok(value)
        });
        if balance.used_backup || balance.result.is_err() {
            snapshot.replace(Value::Null);
        }
        json!({"balance":balance.result.ok().map(|amount|json!({"units":amount.0.to_string(),"time":v["now"],"backup":balance.used_backup}))})
    };
    if n.valid_stake_id(id) {
        result["stake"] = match n.stake_with(owner, id, &snapshot.into_inner(), send) {
            Ok(amount) => json!({"id":id,"balance":{"units":amount.0.to_string(),"time":v["now"]}}),
            Err(_) => Value::Null,
        };
    }
    Ok(result)
}
