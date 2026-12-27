//! Synthetic addresses and offline response contracts for the native asset adapters.
use super::*;
use crate::{NETWORKS, address::crc16};
use blake2::Blake2b512;
use data_encoding::{BASE32_NOPAD, BASE64URL_NOPAD};

fn address(n: &Network) -> String {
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
 Near=>rpc(json!({"amount":"1"})),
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
                    assert_eq!(url, "https://mempool.kilombino.com/api/v1/prices");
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
    let result = btc.balance_with_backup(&a, |url, body| {
        calls.set(calls.get() + 1);
        assert!(body.is_none());
        if calls.get() == 1 {
            assert_eq!(url, format!("https://mempool.space/api/address/{a}"));
            return Err("DNS lookup failed");
        }
        assert_eq!(url, format!("https://blockstream.info/api/address/{a}"));
        Ok(json!({"address":a,"chain_stats":{"funded_txo_sum":70,"spent_txo_sum":30}}))
    });
    assert_eq!(result, Ok(AtomicAmount(40)));
    assert_eq!(calls.get(), 2);
    let result = btc.balance_with_backup(&a, |url, _| {
        assert!(url.starts_with("https://mempool.space/"));
        Ok(json!({"address":a,"chain_stats":{"funded_txo_sum":0,"spent_txo_sum":0}}))
    });
    assert_eq!(result, Ok(AtomicAmount(0)));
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
        let result=n.price_with_backup(|url|{
            if n.slug=="xbt"{
                if url=="https://mempool.kilombino.com/api/v1/prices"{return Err("offline")}
                assert_eq!(url,"https://mempool.guide/api/v1/prices");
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
            "https://mempool.kilombino.com/api/v1/prices" => Err("Request timed out"),
            "https://mempool.guide/api/v1/prices" => Ok(json!({"USD":5,"time":now})),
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
    let mut targets = 0;
    for n in NETWORKS
        .iter()
        .filter(|n| selected.is_empty() || selected.contains(&n.slug))
    {
        targets += 1;
        let mut balance_ok = !n.enabled();
        if n.enabled() {
            balance_targets += 1;
            let a = probe_address(n);
            for route in [Some(*n), n.backup()].into_iter().flatten() {
                let result = route.fetch(&a, |url, body| client.request(url, body));
                balance_ok |= result.is_ok();
                println!(
                    "{:<12} balance {:<48} {}",
                    n.slug,
                    route.host,
                    result.map(|_| "OK").unwrap_or_else(|e| e)
                );
            }
        } else {
            println!("{:<12} balance skipped (price only)", n.slug)
        }
        let (primary, backup) = *prices.entry(n.coin).or_insert_with(|| {
            let get = |url: &str| client.request(url, None);
            let primary = n.fetch_price(get).map(|_| "OK");
            let backup = n.alternate_price(get).map(|_| "OK");
            (primary, backup)
        });
        let primary_host = if n.coin.is_empty() {
            n.host
        } else {
            "coins.llama.fi"
        };
        println!(
            "{:<12} USD     {:<48} {}",
            n.slug,
            primary_host,
            primary.unwrap_or_else(|e| e)
        );
        println!(
            "{:<12} USD     {:<48} {}",
            n.slug,
            if matches!(n.kind, Blake) {
                n.backup().unwrap().host
            } else if n.kraken_pair().is_some() {
                "api.kraken.com"
            } else {
                "api.coingecko.com"
            },
            backup.unwrap_or_else(|e| e)
        );
        balances += usize::from(n.enabled() && balance_ok);
        quotes += usize::from(primary.is_ok() || backup.is_ok());
        if !balance_ok || (primary.is_err() && backup.is_err()) {
            failed.push(n.slug);
        }
    }
    println!("Balances {balances}/{balance_targets} · USD quotes {quotes}/{targets}");
    assert!(
        failed.is_empty(),
        "Incomplete lookups for {}",
        failed.join(", ")
    );
}
