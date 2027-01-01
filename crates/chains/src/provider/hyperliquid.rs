//! HyperCore read-only balances, keyed by token index rather than display ticker.
use super::*;
use std::collections::{BTreeMap, BTreeSet};

pub const HYPE_INDEX: u32 = 150;
const USDC_INDEX: u32 = 0;
const ONE_USD: u128 = 1_000_000_000_000;

pub struct Position {
    pub index: u32,
    pub included: bool,
    pub symbol: String,
    pub units: u128,
    pub decimals: u8,
    pub price: Option<Quote>,
    pub previous: Option<Quote>,
}

pub struct Balances {
    pub spot: Result<Vec<Position>>,
    pub earn: Result<Vec<Position>>,
}

fn index(v: &Value) -> Result<u32> {
    u32::try_from(v.as_u64().ok_or(INVALID)?).map_err(|_| INVALID)
}

fn amount(v: &Value) -> Result<(u128, u8)> {
    let raw = v.as_str().ok_or(INVALID)?;
    let d = raw.split_once('.').map_or(0, |(_, f)| f.len());
    if d > 38 || raw.ends_with('.') {
        return Err(INVALID);
    }
    Ok((decimal(v, d as u8)?, d as u8))
}

fn price(v: &Value) -> Option<u128> {
    decimal(v, 12).ok().filter(|n| *n > 0)
}

#[derive(Default)]
struct Market {
    symbol: Option<String>,
    current: Option<u128>,
    previous: Option<u128>,
}

fn markets(ctx: &Value, reserves: &Value) -> BTreeMap<u32, Market> {
    let mut out = BTreeMap::<u32, Market>::new();
    for t in ctx[0]["tokens"].as_array().into_iter().flatten() {
        if let Ok(id) = index(&t["index"]) {
            out.entry(id).or_default().symbol = t["name"]
                .as_str()
                .filter(|s| token::valid_symbol(s))
                .map(str::to_owned);
        }
    }
    for pair in ctx[0]["universe"].as_array().into_iter().flatten() {
        // Only direct USDC pairs provide a dollar estimate.
        if pair["tokens"][1] != 0 || pair["tokens"][0] == 0 {
            continue;
        }
        let (Ok(id), Ok(market)) = (index(&pair["tokens"][0]), index(&pair["index"])) else {
            continue;
        };
        let row = &ctx[1][market as usize];
        if row.get("coin").is_some_and(|coin| coin != &pair["name"]) {
            continue;
        }
        let entry = out.entry(id).or_default();
        entry.current = price(&row["markPx"]);
        entry.previous = price(&row["prevDayPx"]);
    }
    for row in reserves.as_array().into_iter().flatten() {
        if let Ok(id) = index(&row[0]) {
            let entry = out.entry(id).or_default();
            entry.current = entry.current.or_else(|| price(&row[1]["oraclePx"]));
        }
    }
    out
}

fn positions(data: &Value, earn: bool, names: &BTreeMap<u32, &str>) -> Result<Vec<Position>> {
    let mut out = vec![];
    let mut seen = BTreeSet::new();
    let rows = if earn {
        &data["tokenToState"]
    } else {
        &data["balances"]
    };
    for row in rows.as_array().ok_or(INVALID)? {
        let (id, raw) = if earn {
            (index(&row[0])?, &row[1]["supply"]["value"])
        } else {
            let coin = row["coin"].as_str().ok_or(INVALID)?;
            // Outcome contracts have no spot token index.
            if row.get("token").is_none()
                && (coin.starts_with('+') || coin.starts_with('o'))
                && coin[1..].parse::<u32>().is_ok()
            {
                continue;
            }
            if coin == "HYPE" {
                continue;
            }
            (index(&row["token"])?, &row["total"])
        };
        if !seen.insert(id) {
            return Err(INVALID);
        }
        if !earn && let Some(debt) = raw.as_str().and_then(|s| s.strip_prefix('-')) {
            amount(&json!(debt))?;
            continue;
        }
        let (units, decimals) = amount(raw)?;
        if units == 0 {
            continue;
        }

        let symbol = names
            .get(&id)
            .copied()
            .filter(|s| token::valid_symbol(s))
            .map_or_else(
                || match id {
                    USDC_INDEX => "USDC".into(),
                    HYPE_INDEX => "HYPE".into(),
                    _ => format!("T{id}"),
                },
                str::to_owned,
            );
        if !earn && (id == HYPE_INDEX || symbol == "HYPE") {
            continue;
        }
        out.push(Position {
            index: id,
            included: false,
            symbol,
            units,
            decimals,
            price: None,
            previous: None,
        });
    }
    out.sort_by_key(|p| p.index);
    Ok(out)
}

/// Read native HYPE and its related positions from one spot snapshot.
pub fn lookup(
    n: &Network,
    owner: &str,
    request: impl Fn(&str, Option<Value>) -> Result<Value>,
) -> Result<(Result<AtomicAmount>, Balances)> {
    if !matches!(n.kind, Spot) || !n.validate(owner) {
        return Err("Invalid Hyperliquid account");
    }
    let snapshot = std::cell::RefCell::new(Value::Null);
    let balance = n.balance_lookup(owner, |url, body| {
        let response = request(url, body)?;
        snapshot.replace(response.clone());
        Ok(response)
    });
    let url = format!("https://{}/info", n.host);
    Ok((
        balance.result,
        fetch(&snapshot.into_inner(), owner, |body| {
            request(&url, Some(body))
        }),
    ))
}

pub(super) fn fetch(spot: &Value, owner: &str, post: impl Fn(Value) -> Result<Value>) -> Balances {
    let earn = post(json!({"type":"borrowLendUserState","user":owner}));
    let names = spot["balances"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| Some((index(&r["token"]).ok()?, r["coin"].as_str()?)))
        .collect();
    let mut earn = earn.and_then(|v| positions(&v, true, &names));
    // Portfolio margin can auto-supply idle spot collateral. Count it once
    // when the spot snapshot explicitly reports supply covered by its total.
    if spot["portfolioMarginEnabled"] == true
        && let Ok(rows) = &mut earn
    {
        for balance in spot["balances"].as_array().into_iter().flatten() {
            let (Ok(id), Ok((total, td)), Ok((supply, sd))) = (
                index(&balance["token"]),
                amount(&balance["total"]),
                amount(&balance["supplied"]),
            ) else {
                continue;
            };
            if supply > 0
                && BigUint::from(total) * BigUint::from(10u8).pow(sd.into())
                    >= BigUint::from(supply) * BigUint::from(10u8).pow(td.into())
                && let Some(row) = rows.iter_mut().find(|r| r.index == id)
            {
                row.included = true;
            }
        }
    }
    let mut spot = positions(spot, false, &names);
    if spot.iter().chain(earn.iter()).any(|rows| !rows.is_empty()) {
        let ctx = post(json!({"type":"spotMetaAndAssetCtxs"})).unwrap_or_default();
        let reserves = post(json!({"type":"allBorrowLendReserveStates"})).unwrap_or_default();
        let prices = markets(&ctx, &reserves);
        for row in spot.iter_mut().chain(earn.iter_mut()).flatten() {
            if let Some(m) = prices.get(&row.index) {
                if let Some(symbol) = &m.symbol
                    && (symbol == "HYPE") == (row.index == HYPE_INDEX)
                {
                    row.symbol = symbol.clone();
                }
                row.price = m.current.map(Quote);
                // HyperCore quotes spot in USDC. Its base unit has no USDC/USDC
                // market, so apply the same parity convention at both times.
                let previous = match (row.index, row.symbol.as_str(), m.current, m.previous) {
                    (USDC_INDEX, "USDC", Some(ONE_USD), None) => Some(ONE_USD),
                    _ => m.current.and(m.previous),
                };
                row.previous = previous.map(Quote);
            }
        }
    }
    Balances { spot, earn }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hyperliquid_spot_earn_and_native_are_distinct() {
        let owner = format!("0x{}", "ab".repeat(20));
        let snapshot = json!({"balances":[
            {"coin":"HYPE","token":150,"total":"3.6"},
            {"coin":"USDC","token":0,"total":"14.01000001","hold":"1.5"},
            {"coin":"DEMO","token":9,"total":"0.001"},
            {"coin":"EMPTY","token":10,"total":"0.0"},
            {"coin":"DEBT","token":11,"total":"-2.2"},
            {"coin":"+10","total":"1.0"}
        ]});
        let balances = fetch(&snapshot, &owner, |req| {
            match req["type"].as_str().unwrap() {
                "borrowLendUserState" => {
                    assert_eq!(req["user"], owner);
                    Ok(json!({"tokenToState":[
                        [150,{"supply":{"value":"0.12"}}],
                        [0,{"supply":{"basis":"41","value":"42.12345678"}}],
                        [11,{"borrow":{"value":"6"},"supply":{"value":"0.0"}}]
                    ]}))
                }
                "spotMetaAndAssetCtxs" => {
                    assert!(req.get("user").is_none());
                    Ok(json!([{"tokens":[{"index":9,"name":"DEMO"}],"universe":[
                        {"index":0,"tokens":[9,0],"name":"@0"}
                    ]},[{"coin":"@0","markPx":"1.2","prevDayPx":"1.1"}]]))
                }
                "allBorrowLendReserveStates" => {
                    assert!(req.get("user").is_none());
                    Ok(json!([[0,{"oraclePx":"1.0"}],[150,{"oraclePx":"20.4"}]]))
                }
                _ => panic!("unexpected lookup"),
            }
        });
        let spot = balances.spot.unwrap();
        let earn = balances.earn.unwrap();
        assert_eq!(spot.len(), 2);
        assert_eq!(earn.len(), 2);
        assert_eq!((spot[0].units, spot[0].decimals), (1_401_000_001, 8));
        assert_eq!(spot[1].price.as_ref().unwrap().0, 1_200_000_000_000);
        assert_eq!(spot[1].previous.as_ref().unwrap().0, 1_100_000_000_000);
        assert_eq!(earn[0].units, 4_212_345_678);
        for row in [&spot[0], &earn[0]] {
            assert_eq!(row.previous.as_ref().unwrap().0, ONE_USD);
        }
        assert!(earn[1].previous.is_none());
        assert!(!earn[0].included);
        assert_eq!(earn[1].symbol, "HYPE");
        assert_eq!(earn[1].price.as_ref().unwrap().0, 20_400_000_000_000);
    }

    #[test]
    fn hyperliquid_parity_requires_base_index_symbol_and_current_quote() {
        let snapshot = json!({"balances":[
            {"coin":"USDC","token":0,"total":"1"},
            {"coin":"USDC","token":42,"total":"1"}
        ]});
        for oracle in ["0.999", "invalid"] {
            let balances = fetch(&snapshot, "fixture", |req| match req["type"].as_str() {
                Some("allBorrowLendReserveStates") => {
                    Ok(json!([[0,{"oraclePx":oracle}],[42,{"oraclePx":"1"}]]))
                }
                _ => Err("offline"),
            });
            assert!(balances.spot.unwrap().iter().all(|p| p.previous.is_none()));
        }
    }

    #[test]
    fn hyperliquid_partial_failures_do_not_erase_other_balances() {
        let snapshot = json!({"balances":[{"coin":"USDC","token":0,"total":"42.125","supplied":"41"}],"portfolioMarginEnabled":true});
        let read = |req: Value| {
            if req["type"] == "borrowLendUserState" {
                Ok(json!({"tokenToState":[[0,{"supply":{"value":"41"}}]]}))
            } else {
                Err("offline")
            }
        };
        let results = fetch(&snapshot, "fixture", read);
        assert!(results.earn.unwrap()[0].included);
        assert!(results.spot.unwrap()[0].price.is_none());
        let results = fetch(&snapshot, "fixture", |_| Err("offline"));
        assert!(results.earn.is_err());
        assert_eq!(results.spot.unwrap().len(), 1);
        let invalid = json!({"balances":[{"coin":"BAD","token":5,"total":"bad"}]});
        let results = fetch(&invalid, "fixture", read);
        assert!(results.spot.is_err());
        assert_eq!(results.earn.unwrap()[0].symbol, "USDC");
        let dup = json!({"balances":[snapshot["balances"][0],snapshot["balances"][0]]});
        assert!(fetch(&dup, "fixture", read).spot.is_err());
    }
}
