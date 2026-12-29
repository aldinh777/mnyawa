//! Synthetic addresses and offline response contracts for the native asset adapters.
use super::*;
use crate::{NETWORKS, address::crc16};
use blake2::Blake2b512;
use data_encoding::{BASE32_NOPAD, BASE64URL_NOPAD};

pub(super) fn address(n: &Network) -> String {
    match n.kind {
        Bitcoin | Blake | Tron | Doge | Zcash => {
            let mut b = match n.kind {
                Tron => vec![65],
                Doge => vec![30],
                Zcash => vec![28, 184],
                _ => vec![0],
            };
            b.extend([7; 20]);
            bs58::encode(b).with_check().into_string()
        }
        Evm(_) | Spot => format!("0x{}", "af".repeat(20)),
        Solana => bs58::encode([7; 32]).into_string(),
        Sui | Stark => format!("0x{}", "01".repeat(32)),
        Near => "synthetic.near".into(),
        Xrp => bs58::encode([0; 21])
            .with_alphabet(bs58::Alphabet::RIPPLE)
            .with_check()
            .into_string(),
        Tao | Dot => {
            let mut b = vec![if matches!(n.kind, Tao) { 42 } else { 0 }];
            b.extend([7; 32]);
            let sum = Blake2b512::new()
                .chain_update(b"SS58PRE")
                .chain_update(&b)
                .finalize();
            b.extend(&sum[..2]);
            bs58::encode(b).into_string()
        }
        Stellar => {
            let mut b = vec![48];
            b.extend([7; 32]);
            b.extend(crc16(&b).to_le_bytes());
            BASE32_NOPAD.encode(&b)
        }
        Kaspa => format!("kaspa:{}kx9awp4e", "q".repeat(53)),
        Cardano => {
            bech32::encode::<bech32::Bech32>(bech32::Hrp::parse("addr").unwrap(), &[1; 57]).unwrap()
        }
        Inj => {
            bech32::encode::<bech32::Bech32>(bech32::Hrp::parse("inj").unwrap(), &[7; 20]).unwrap()
        }
        Ton => {
            let mut b = vec![17, 0];
            b.extend([7; 32]);
            b.extend(crc16(&b).to_be_bytes());
            BASE64URL_NOPAD.encode(&b)
        }
        Icp => hex::encode([crc32fast::hash(&[7; 28]).to_be_bytes().as_slice(), &[7; 28]].concat()),
        Private => unreachable!(),
    }
}

fn rpc(result: Value) -> Value {
    json!({"jsonrpc":"2.0","id":1,"result":result})
}
#[test]
fn each_public_adapter_accepts_one_atomic_unit_and_rejects_malformed_data() {
    assert_eq!(NETWORKS.len(), 31);
    for n in NETWORKS {
        assert!(
            n.fetch("invalid input", |_, _| panic!("unexpected disclosure"))
                .is_err()
        );
        if !n.enabled() {
            assert_eq!(n.slug, "xmr");
            continue;
        }
        let a = address(n);
        assert!(n.validate(&a), "{}", n.slug);
        assert!(n.fetch(&a, |_, _| Ok(json!({}))).is_err(), "{}", n.slug);
        let amount=n.fetch(&a,|url,body|{
 assert!(url.starts_with(&format!("https://{}",n.host)));
 let body=body.unwrap_or(Value::Null);
 let method=body["method"].as_str();
 Ok(match n.kind{
 Evm(id) if method==Some("eth_chainId")=>rpc(json!(format!("0x{id:x}"))),
 Evm(_)=>{assert_eq!(method,Some("eth_getBalance"));assert_eq!(body["params"][0],a);rpc(json!("0x1"))}
 Bitcoin|Blake=>json!({"address":a,"chain_stats":{"funded_txo_sum":12,"spent_txo_sum":11}}),
 Solana=>rpc(json!({"value":1})),
 Zcash=>json!({"data":{"address":a,"balanceZat":"1"}}),
 Sui=>json!({"data":{"address":{"balance":{"totalBalance":"1"}}}}),
 Near=>json!({"account_id":a,"state":{"balance":"1"}}),
 Spot=>json!({"balances":[{"coin":"HYPE","total":"0.00000001"}]}),
 Tron=>json!({"address":a,"balance":1}),
 Xrp=>json!({"result":{"validated":true,"account_data":{"Account":a,"Balance":"1"}}}),
 Stark if method==Some("starknet_chainId")=>rpc(json!("0x534e5f4d41494e")),
 Stark=>rpc(json!(["0x1","0x0"])),
 Tao|Dot=>{let mut b=[0;80];b[16]=1;rpc(json!(format!("0x{}",hex::encode(b))))}
 Stellar=>json!({"account_id":a,"balances":[{"asset_type":"native","balance":"0.0000001"}]}),
 Kaspa=>json!({"address":a,"balance":1}),
 Cardano=>json!([{"address":a,"balance":"1"}]),
 Ton=>json!({"ok":true,"result":"1"}),
 Inj=>json!({"balance":{"denom":"inj","amount":"1"}}),
 Icp=>json!({"balances":[{"currency":{"symbol":"ICP","decimals":8},"value":"1"}]}),
 Doge=>json!({"address":a,"balance":1}),
 Private=>unreachable!()
 })
 });
        assert_eq!(amount, Ok(AtomicAmount(1)), "{}", n.slug);
    }
}

#[test]
fn fastnear_checks_account_identity_and_falls_back_to_final_rpc() {
    let n = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
    let id = "fixture.near";
    for balance in [0u128, 10u128.pow(25)] {
        let lookup=n.balance_lookup(id,|url,body| {
            assert_eq!(url,"https://api.fastnear.com/v1/account/fixture.near/full");
            assert!(body.is_none());
            Ok(json!({"account_id":id,"state":{"balance":balance.to_string(),"locked":"77"},"tokens":[{"balance":"8"}]}))
        });
        assert!(!lookup.used_backup);
        assert_eq!(lookup.result, Ok(AtomicAmount(balance)));
    }
    for bad in [
        json!({"account_id":"wrong.near","state":{"balance":"9"}}),
        json!({"account_id":id,"state":null}),
    ] {
        let lookup = n.balance_lookup(id, |url, body| {
            let Some(body) = body else {
                return Ok(bad.clone());
            };
            assert_eq!(url, "https://free.rpc.fastnear.com");
            assert_eq!(
                body["params"],
                json!({"request_type":"view_account","finality":"final","account_id":id})
            );
            Ok(rpc(json!({"amount":"7"})))
        });
        assert!(lookup.used_backup);
        assert_eq!(lookup.result, Ok(AtomicAmount(7)));
    }
}

#[test]
fn wrong_network_never_receives_address() {
    let n = NETWORKS.iter().find(|n| n.slug == "eth").unwrap();
    assert_eq!(
        n.fetch(&address(n), |_, body| {
            assert_eq!(body.unwrap()["method"], "eth_chainId");
            Ok(rpc(json!("0x38")))
        }),
        Err("Wrong network")
    );
}

#[test]
fn usd_balance_uses_full_units_and_distinguishes_subcent_values() {
    let dollar = Quote(1_000_000_000_000);
    assert_eq!(usd_balance(AtomicAmount(0), 6, &dollar), "$0.00");
    assert_eq!(usd_balance(AtomicAmount(9_999), 6, &dollar), "<$0.01");
    assert_eq!(usd_balance(AtomicAmount(10_000), 6, &dollar), "$0.01");
    let price = Quote(100_000_000_000_000_000);
    assert_eq!(usd_balance(AtomicAmount(1234), 8, &price), "$1.23");
}

#[test]
fn exact_quote_and_value() {
    let q = quote(&serde_json::from_str("123.456789123456").unwrap()).unwrap();
    assert_eq!(q.display(), "123.456789123456");
    assert_eq!(valuation(AtomicAmount(150_000_000), 8, &q), "185.19");
    assert_eq!(
        quote(&serde_json::from_str("5e-7").unwrap())
            .unwrap()
            .display(),
        "0.0000005"
    );
    assert!(quote(&json!(null)).is_err());
    assert!(quote(&json!(-1)).is_err());
    assert_eq!(valuation(AtomicAmount(0), 24, &q), "0.00");
    assert!(uint(&json!("1.0")).is_err());
}

#[test]
fn price_requests_are_asset_only_and_reject_stale_quotes() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    for n in NETWORKS {
        let (price, time) = n
            .fetch_price(|url| {
                if n.slug == "xbt" {
                    assert_eq!(url, "https://xbt.live/api/v1/prices");
                    return Ok(json!({"USD":2,"time":now}));
                }
                assert!(!n.coin.is_empty());
                let key = format!("coingecko:{}", n.coin);
                assert_eq!(url, format!("https://coins.llama.fi/prices/current/{key}"));
                Ok(json!({"coins":{key:{"price":2,"timestamp":now}}}))
            })
            .unwrap();
        assert_eq!(time, now);
        assert_eq!(price.display(), "2.00");
    }
    assert!(
        NETWORKS[0]
            .fetch_price(|_| Ok(json!({"coins":{"coingecko:bitcoin":{"price":2,"timestamp":1}}})))
            .is_err()
    );
}

#[test]
fn bitcoin_retries_one_confirmed_balance_lookup_without_history() {
    let btc = &NETWORKS[0];
    let a = address(btc);
    let calls = std::cell::Cell::new(0);
    let lookup = btc.balance_lookup(&a, |url, body| {
        calls.set(calls.get() + 1);
        assert!(body.is_none());
        if calls.get() == 1 {
            assert_eq!(
                url,
                format!("https://mempool.cakewallet.com/api/address/{a}")
            );
            return Err("DNS lookup failed");
        }
        assert_eq!(url, format!("https://mempool.emzy.de/api/address/{a}"));
        Ok(json!({"address":a,"chain_stats":{"funded_txo_sum":70,"spent_txo_sum":30}}))
    });
    assert!(lookup.used_backup);
    assert_eq!(lookup.result, Ok(AtomicAmount(40)));
    assert_eq!(calls.get(), 2);
    let lookup = btc.balance_lookup(&a, |url, _| {
        assert!(url.starts_with("https://mempool.cakewallet.com/"));
        Ok(json!({"address":a,"chain_stats":{"funded_txo_sum":0,"spent_txo_sum":0}}))
    });
    assert!(!lookup.used_backup);
    assert_eq!(lookup.result, Ok(AtomicAmount(0)));
}

#[test]
fn evm_checks_backup_before_disclosing_address() {
    let eth = NETWORKS.iter().find(|n| n.slug == "eth").unwrap();
    let result = eth.balance_with_backup(&address(eth), |url, v| {
        assert_eq!(v.unwrap()["method"], "eth_chainId");
        if url.contains(eth.host) {
            return Err("Rate limited");
        }
        Ok(rpc(json!("0x38")))
    });
    assert_eq!(result, Err("Wrong network"));
}

#[test]
fn alternate_prices_require_fresh_asset_specific_usd() {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    for n in NETWORKS {
        let lookup=n.price_lookup(|url|{
            if n.slug=="xbt"{
                if url=="https://xbt.live/api/v1/prices"{return Err("offline")}
                assert_eq!(url,"https://mempool.kilombino.com/api/v1/prices");
                return Err("offline")
            }
            if url.starts_with("https://coins.llama.fi/"){return Err("Rate limited")}
            if matches!(n.slug,"btc"|"xmr"){
                let (pair,key)=if n.slug=="btc"{("XBTUSD","XXBTZUSD")}else{("XMRUSD","XXMRZUSD")};
                assert_eq!(url,format!("https://api.kraken.com/0/public/Trades?pair={pair}"));
                return Ok(json!({"error":[],"result":{(key):[["22.00000","0.1",now,"s","l","",3]]}}))
            }
            assert_eq!(url,format!("https://api.coingecko.com/api/v3/simple/price?ids={}&vs_currencies=usd&include_last_updated_at=true",n.coin));
            Ok(json!({(n.coin):{"usd":22,"last_updated_at":now}}))
        });
        assert!(lookup.used_backup);
        let result = lookup.result;
        if n.slug == "xbt" {
            assert!(result.is_err())
        } else {
            assert_eq!(result.unwrap().0.display(), "22.00")
        }
    }
    assert!(
        NETWORKS[1]
            .price_with_backup(|_| Ok(json!({"monero":{"usd":42,"last_updated_at":1}})))
            .is_err()
    );
}

#[test]
fn blake_quote_retries_only_on_the_same_chain() {
    let n = NETWORKS.iter().find(|n| n.slug == "xbt").unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let quote = n
        .price_with_backup(|url| match url {
            "https://xbt.live/api/v1/prices" => Err("Request timed out"),
            "https://mempool.kilombino.com/api/v1/prices" => Ok(json!({"USD":5,"time":now})),
            _ => panic!("unexpected provider"),
        })
        .unwrap();
    assert_eq!(quote.0.display(), "5.00");
}

#[test]
fn missing_accounts_never_become_confirmed_zero() {
    for (slug, body, error) in [
        ("trx", json!({}), "TRON account not found"),
        ("ada", json!([]), "Cardano address not found"),
        (
            "xrp",
            json!({"result":{"error":"actNotFound"}}),
            "XRP account not found",
        ),
        (
            "zec",
            json!({"data":null}),
            "Zcash address data unavailable",
        ),
    ] {
        let n = NETWORKS.iter().find(|n| n.slug == slug).unwrap();
        assert_eq!(n.fetch(&address(n), |_, _| Ok(body.clone())), Err(error));
    }
}

#[test]
fn robinhood_checks_chain_before_account() {
    let n = NETWORKS.iter().find(|n| n.slug == "robinhood").unwrap();
    let result = n.balance_with_backup(&address(n), |url, body| {
        assert_eq!(url, "https://robinhood-rpc.publicnode.com");
        assert_eq!(body.unwrap()["method"], "eth_chainId");
        Ok(rpc(json!("0x1")))
    });
    assert_eq!(result, Err("Wrong network"));
}

// Public null or burn destinations for APIs that omit unused addresses.
// These are read-only probes, never payment recipients. See docs/TESTING.md.
fn probe_address(n: &Network) -> String {
    match n.kind {
        Tron => bs58::encode([&[65u8][..], &[0; 20]].concat())
            .with_check()
            .into_string(),
        Xrp => "rrrrrrrrrrrrrrrrrNAMEtxvNvQ".into(),
        Stellar => "GAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAWHF".into(),
        Cardano => "addr1w8w7a70epjq8vxr86gm3ewuqqw6d24vm572kgrnsgt9qrmgjep53u".into(),
        _ => address(n),
    }
}

#[test]
fn public_probe_addresses_are_valid_and_distinct_from_missing_account_cases() {
    for n in NETWORKS.iter().filter(|n| n.enabled()) {
        let probe = probe_address(n);
        assert!(n.validate(&probe), "invalid probe for {}", n.slug);
        if matches!(n.kind, Tron | Xrp | Stellar | Cardano) {
            assert_ne!(probe, address(n));
        }
    }
}

fn provider_table(rows: &[[&str; 5]], color: bool) -> String {
    let header = ["Network", "Check", "Route", "Provider", "Result"];
    let mut widths = header.map(str::len);
    for row in rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = (*width).max(cell.len());
        }
    }
    let rules = widths.map(|w| "─".repeat(w + 2));
    let divider = format!("├{}┤", rules.join("┼"));
    let check_divider = format!("│{}├{}┤", " ".repeat(widths[0] + 2), rules[1..].join("┼"));
    let line = |row: [&str; 5], highlight: bool| {
        let mut cells = String::new();
        for (i, (cell, width)) in row.into_iter().zip(widths).enumerate() {
            let tone = match (i, cell) {
                (3, "-") => None,
                (3, _) => Some(36),
                (4, "OK") => Some(32),
                (4, "Skipped (price only)") => Some(33),
                (4, _) => Some(31),
                _ => None,
            };
            if let Some(code) = tone.filter(|_| highlight) {
                cells.push_str(&format!("│ \x1b[{code}m{cell:<width$}\x1b[0m "));
            } else {
                cells.push_str(&format!("│ {cell:<width$} "));
            }
        }
        cells + "│"
    };
    let mut lines = vec![format!("┌{}┐", rules.join("┬")), line(header, false)];
    let mut previous = None;
    for &row in rows {
        let mut visible = row;
        match previous {
            Some((network, check)) if network == row[0] => {
                visible[0] = "";
                if check == row[1] {
                    visible[1] = "";
                } else {
                    lines.push(check_divider.clone());
                }
            }
            _ => lines.push(divider.clone()),
        }
        lines.push(line(visible, color));
        previous = Some((row[0], row[1]));
    }
    lines.push(format!("└{}┘", rules.join("┴")));
    lines.join("\n")
}

#[test]
fn provider_table_merges_labels_and_keeps_colors_out_of_logs() {
    let rows = [
        [
            "btc",
            "Balance",
            "Primary",
            "example.test",
            "Could not connect to provider",
        ],
        ["btc", "Balance", "Backup", "backup.example.test", "OK"],
        ["btc", "Price", "Primary", "price.test", "OK"],
        ["btc", "Price", "Backup", "backup.price.test", "OK"],
        ["xmr", "Balance", "-", "-", "Skipped (price only)"],
    ];
    let table = provider_table(&rows, false);
    let lines: Vec<_> = table.lines().collect();
    assert_eq!(lines.len(), 11);
    assert!(
        lines
            .iter()
            .all(|line| line.chars().count() == lines[0].chars().count())
    );
    assert!(lines[3].ends_with("│ Could not connect to provider │"));
    assert!(lines[4].starts_with("│         │         │ Backup  │"));
    assert!(lines[5].starts_with("│         ├─────────┼"));
    assert!(lines[6].starts_with("│         │ Price   │ Primary │"));
    assert!(lines[7].starts_with("│         │         │ Backup  │"));
    assert_eq!(lines[8], lines[2]);
    assert!(lines[9].starts_with("│ xmr     │ Balance │"));
    assert!(!table.contains('\x1b'));
    let mut colored = provider_table(&rows, true);
    for escape in ["\x1b[36m", "\x1b[31m", "\x1b[32m", "\x1b[33m", "\x1b[0m"] {
        assert!(colored.contains(escape));
        colored = colored.replace(escape, "");
    }
    assert_eq!(colored, table);
}

// Count provider checks, including only the first quote pair per asset.
fn check_count(networks: &[&Network]) -> usize {
    let mut assets = std::collections::HashSet::new();
    let mut count = 0;
    for n in networks {
        if n.enabled() {
            count += 1 + usize::from(n.backup().is_some());
        }
        if assets.insert(n.coin) {
            count += 2;
        }
    }
    count
}

fn progress_bar(done: usize, total: usize, label: &str) -> String {
    let filled = 24 * done / total;
    format!(
        "Checking [{}{}] {:3}% {done:>3}/{total}  {label:<22}",
        "█".repeat(filled),
        "░".repeat(24 - filled),
        100 * done / total,
    )
}

#[test]
fn provider_progress_counts_routes_and_shared_quotes() {
    let network = |slug: &str| NETWORKS.iter().find(|n| n.slug == slug).unwrap();
    assert_eq!(check_count(&[network("xmr")]), 2);
    assert_eq!(check_count(&[network("btc")]), 4);
    let eth = network("eth");
    let base = network("base");
    assert_eq!(
        check_count(&[eth, base]),
        check_count(&[eth]) + check_count(&[base]) - 2
    );
    let start = progress_bar(0, 4, "btc balance");
    let half = progress_bar(2, 4, "btc price");
    let end = progress_bar(4, 4, "Complete");
    assert!(start.contains("  0%   0/4  btc balance"));
    assert_eq!(half.matches('█').count(), 12);
    assert!(end.contains("100%   4/4  Complete"));
    assert_eq!(start.chars().count(), end.chars().count());
}

// Explicitly opt in. This only uses public API fixtures and never loads a profile.
#[test]
#[ignore = "contacts live balance and USD providers"]
fn live_providers() {
    let filter = std::env::var("MNYAWA_PROBE_NETWORKS").unwrap_or_default();
    let selected: Vec<_> = filter.split_whitespace().collect();
    assert!(
        selected
            .iter()
            .all(|slug| NETWORKS.iter().any(|n| n.slug == *slug)),
        "unknown network slug"
    );
    let client = Client::new().unwrap();
    let mut prices = std::collections::HashMap::new();
    let mut failed = Vec::new();
    let mut balances = 0;
    let mut balance_targets = 0;
    let mut quotes = 0;
    let mut rows = Vec::new();
    let networks: Vec<_> = NETWORKS
        .iter()
        .filter(|n| selected.is_empty() || selected.contains(&n.slug))
        .collect();
    let targets = networks.len();
    let total = check_count(&networks);
    let interactive = std::io::IsTerminal::is_terminal(&std::io::stderr());
    let mut done = 0;
    let mut checking = |slug: &str, kind: &str| {
        if interactive {
            eprint!("\r{}", progress_bar(done, total, &format!("{slug} {kind}")));
        }
        done += 1;
    };
    for n in networks {
        let mut balance_ok = !n.enabled();
        if n.enabled() {
            balance_targets += 1;
            let a = probe_address(n);
            for (i, route) in [Some(*n), n.backup()].into_iter().flatten().enumerate() {
                checking(n.slug, "balance");
                let result = route.fetch(&a, |url, body| client.request(url, body));
                balance_ok |= result.is_ok();
                rows.push([
                    n.slug,
                    "Balance",
                    if i == 0 { "Primary" } else { "Backup" },
                    route.host,
                    result.map(|_| "OK").unwrap_or_else(|e| e),
                ]);
            }
        } else {
            rows.push([n.slug, "Balance", "-", "-", "Skipped (price only)"]);
        }
        let (primary, backup) = *prices.entry(n.coin).or_insert_with(|| {
            let get = |url: &str| client.request(url, None);
            checking(n.slug, "price");
            let primary = n.fetch_price(get).map(|_| "OK");
            checking(n.slug, "price");
            let backup = n.alternate_price(get).map(|_| "OK");
            (primary, backup)
        });
        let (primary_host, backup_host) = n.price_providers();
        rows.push([
            n.slug,
            "Price",
            "Primary",
            primary_host,
            primary.unwrap_or_else(|e| e),
        ]);
        rows.push([
            n.slug,
            "Price",
            "Backup",
            backup_host,
            backup.unwrap_or_else(|e| e),
        ]);
        balances += usize::from(n.enabled() && balance_ok);
        quotes += usize::from(primary.is_ok() || backup.is_ok());
        if !balance_ok || (primary.is_err() && backup.is_err()) {
            failed.push(n.slug);
        }
    }
    if interactive {
        eprintln!("\r{}", progress_bar(done, total, "Complete"));
    }
    let color = std::io::IsTerminal::is_terminal(&std::io::stdout())
        && std::env::var_os("NO_COLOR").is_none()
        && std::env::var("TERM").as_deref() != Ok("dumb");
    println!("\n{}", provider_table(&rows, color));
    println!("Balances {balances}/{balance_targets} · Prices {quotes}/{targets}");
    assert!(
        failed.is_empty(),
        "Incomplete lookups for {}",
        failed.join(", ")
    );
}

#[test]
fn historical_quotes_are_asset_only_and_match_the_current_provider() {
    let btc = &NETWORKS[0];
    let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
    let blake = NETWORKS.iter().find(|n| n.slug == "xbt").unwrap();
    let now = 1_700_086_400;
    for (network, backup, expected, data) in [
        (
            btc,
            false,
            "https://coins.llama.fi/prices/historical/1700000000/coingecko:bitcoin",
            json!({"coins":{"coingecko:bitcoin":{"price":42,"timestamp":1700000000}}}),
        ),
        (
            btc,
            true,
            "https://api.kraken.com/0/public/OHLC?pair=XBTUSD&interval=5&since=1699999400",
            json!({"error":[],"result":{"XXBTZUSD":[[1699999700,"","","","42"],[1700000900,"","","","7"]]}}),
        ),
        (
            near,
            true,
            "https://api.coingecko.com/api/v3/coins/near/market_chart/range?vs_currency=usd&from=1699996400&to=1700003600",
            json!({"prices":[[1699997000000_u64,5],[1700000000000_u64,42]]}),
        ),
        (
            blake,
            false,
            "https://xbt.live/api/series?m=price&p=24h",
            json!({"m":"price","unit":"usd","points":[[1700000900000_u64,5],[1700000000000_u64,42]]}),
        ),
        (
            blake,
            true,
            "https://mempool.kilombino.com/api/v1/historical-price?currency=USD&timestamp=1700000000",
            json!({"prices":[{"time":1700000000,"USD":42}]}),
        ),
    ] {
        let (price, time) = network
            .previous_price(now, backup, |url| {
                assert_eq!(url, expected);
                Ok(data)
            })
            .unwrap();
        assert_eq!(time, 1_700_000_000);
        assert_eq!(price.unit_price(), "$42.00");
    }
    for data in [
        json!({"m":"price","unit":"btc","points":[[1700000000000_u64,42]]}),
        json!({"m":"hashrate","unit":"usd","points":[[1700000000000_u64,42]]}),
        json!({"m":"price","unit":"usd","points":[[1700001801000_u64,42]]}),
        json!({"m":"price","unit":"usd","points":[[1700000000000_u64,0]]}),
    ] {
        assert!(blake.previous_price(now, false, |_| Ok(data)).is_err());
    }
    for data in [
        json!({"coins":{"coingecko:bitcoin":{"price":42,"timestamp":1700001801}}}),
        json!({"coins":{"coingecko:bitcoin":{"price":0,"timestamp":1700000000}}}),
        json!({"coins":{"coingecko:ethereum":{"price":42,"timestamp":1700000000}}}),
    ] {
        assert!(btc.previous_price(now, false, |_| Ok(data)).is_err());
    }
}
