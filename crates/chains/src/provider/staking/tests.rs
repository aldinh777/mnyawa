use super::*;
use crate::{NETWORKS, provider::fixtures::address};
fn network(slug: &str) -> &'static Network {
    NETWORKS.iter().find(|n| n.slug == slug).unwrap()
}
fn response(result: Value) -> Value {
    json!({"id":1,"jsonrpc":"2.0","result":result})
}
fn words(w: &[u128]) -> Value {
    json!(format!(
        "0x{}",
        w.iter().map(|i| format!("{i:064x}")).collect::<String>()
    ))
}

#[test]
fn near_uses_verified_pools_and_refuses_partial_sums() {
    let n = network("near");
    let a = address(n);
    let snapshot = json!({"account_id":a,"pools":[{"pool_id":"one.near"},{"pool_id":"two.near"}]});
    let fetch = |url: &str, b: Option<Value>| {
        assert_eq!(url, "https://free.rpc.fastnear.com");
        let p = &b.unwrap()["params"];
        assert_eq!(p["method_name"], "get_account_staked_balance");
        let bytes = data_encoding::BASE64
            .decode(p["args_base64"].as_str().unwrap().as_bytes())
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&bytes).unwrap(),
            json!({"account_id":a})
        );
        let amount = if p["account_id"] == "one.near" {
            "10249999999999999999999999"
        } else {
            "1"
        };
        Ok(response(
            json!({"result":serde_json::to_vec(amount).unwrap()}),
        ))
    };
    assert_eq!(
        stake(n, &a, "", &snapshot, &fetch),
        Ok(10_250_000_000_000_000_000_000_000)
    );
    assert!(
        stake(
            n,
            &a,
            "",
            &snapshot,
            &|u, b| if b.as_ref().unwrap()["params"]["account_id"] == "two.near" {
                Err("offline")
            } else {
                fetch(u, b)
            }
        )
        .is_err()
    );
    for pools in [
        json!([{"pool_id":"bad/path"}]),
        json!([{"pool_id":"one.near"},{"pool_id":"one.near"}]),
        Value::Null,
    ] {
        assert!(stake(n, &a, "", &json!({"account_id":a,"pools":pools}), &fetch).is_err());
    }
}

#[test]
fn native_positions_check_owner_units_and_reject_malformed_results() {
    let mut count = 0;
    for n in NETWORKS
        .iter()
        .filter(|n| n.valid_stake_id("") || n.stake_link().is_some())
    {
        count += 1;
        let a = address(n);
        let mut reward = [1u8; 29];
        reward[0] = 0xe1;
        let key = bech32::encode::<bech32::Bech32>(bech32::Hrp::parse("stake").unwrap(), &reward)
            .unwrap();
        let snapshot = match n.slug {
            "near" => continue,
            "ada" => json!([{"address":a,"stake_address":key,"balance":"2"}]),
            "trx" => {
                json!({"address":a,"frozenV2":[{"amount":1},{}],"account_resource":{"delegated_frozenV2_balance_for_energy":1,"acquired_delegated_frozenV2_balance_for_energy":4}})
            }
            _ => Value::Null,
        };
        let id = match n.slug {
            "eth" => "123".to_owned(),
            "avax" => format!(
                "P-{}",
                bech32::encode::<bech32::Bech32>(bech32::Hrp::parse("avax").unwrap(), &[3; 20])
                    .unwrap()
            ),
            _ if n.stake_link().is_some() => a.clone(),
            _ => String::new(),
        };
        assert!(n.valid_stake_id(&id));
        let fetch = |_: &str, b: Option<Value>| {
            let body = b.unwrap_or_default();
            let method = body["method"].as_str().unwrap_or_default();
            Ok(match n.slug {
                "ada" => json!([{"stake_address":key,"delegated_pool":"pool1fixture"}]),
                "trx" => unreachable!(),
                "inj" => {
                    json!({"delegation_responses":[{"delegation":{"delegator_address":a,"validator_address":"fixture"},"balance":{"denom":"inj","amount":"2"}}],"pagination":{"next_key":null}})
                }
                "hypercore" => json!({"delegated":"0.00000002"}),
                "sui" => {
                    json!({"data":{"address":{"objects":{"pageInfo":{"hasNextPage":false},"nodes":[{"contents":{"json":{"principal":"2"}}}]}}}})
                }
                "sol" => response(
                    json!([{"pubkey":bs58::encode([8;32]).into_string(),"account":{"owner":"Stake11111111111111111111111111111111111111","data":{"parsed":{"type":"delegated","info":{"meta":{"authorized":{"withdrawer":a}},"stake":{"delegation":{"stake":"2","deactivationEpoch":"18446744073709551615"}}}}}}}]),
                ),
                "eth" => {
                    json!({"data":{"index":"123","status":"active_ongoing","balance":"2","validator":{"withdrawal_credentials":format!("0x01{}{}","00".repeat(11),&a[2..])}}})
                }
                "avax" => response(json!({"staked":"2"})),
                "ton" => json!({"ok":true,"result":{"exit_code":0,"stack":[["num","0x2"]]}}),
                "icp" => {
                    json!({"balances":[{"currency":{"symbol":"ICP","decimals":8},"value":"2"}]})
                }
                "dot" => response(json!(format!("0x{}1008", "07".repeat(32)))),
                "tao" if body["params"][0] == "SwapRuntimeApi_current_alpha_price" => response(
                    json!(format!("0x{}", hex::encode(500_000_000u64.to_le_bytes()))),
                ),
                "tao" => response(json!(format!("0x04{}04100000000001", "07".repeat(64)))),
                "strk" if method == "starknet_chainId" => response(json!("0x534e5f4d41494e")),
                "strk" if body["params"][0]["calldata"] == json!([]) => response(json!([
                    0,
                    0,
                    0,
                    "0x4718f5a0fc34cc1af16a1cdee98ffb20c31f5cd61d6ab07201858f4287c938d"
                ])),
                "strk" => response(json!(["0x0", "0x2"])),
                "pol" | "mon" | "bsc" if method == "eth_chainId" => response(json!(match n.slug {
                    "pol" => "0x1",
                    "mon" => "0x8f",
                    _ => "0x38",
                })),
                "pol" => response(words(&[2, 1])),
                "mon"
                    if body["params"][0]["data"]
                        .as_str()
                        .unwrap()
                        .starts_with("0x4fd66050") =>
                {
                    response(words(&[1, 0, 96, 1, 42]))
                }
                "mon" => response(words(&[2, 0, 0, 0, 0, 0, 0])),
                "bsc"
                    if body["params"][0]["to"] == "0x0000000000000000000000000000000000002002" =>
                {
                    response(words(&[96, 160, 1, 1, 4, 1, 5]))
                }
                "bsc" => response(words(&[12, 64, 1, 32, 32, 2])),
                _ => unreachable!(),
            })
        };
        let expected = if matches!(n.slug, "eth" | "avax") {
            2_000_000_000
        } else {
            2
        };
        assert_eq!(
            stake(n, &a, &id, &snapshot, &fetch),
            Ok(expected),
            "{}",
            n.slug
        );
        assert!(
            stake(n, &a, &id, &Value::Null, &|_, _| Ok(Value::Null)).is_err(),
            "{}",
            n.slug
        );
    }
    assert_eq!(count, 17);
}
