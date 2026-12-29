use super::*;

type Call<'a> = dyn Fn(&str, &str) -> Result<String> + 'a;

pub(super) fn stake(n: &Network, a: &str, id: &str, request: &Request) -> Amount {
    if n.slug == "avax" {
        let v = rpc(
            request,
            "api.avax.network/ext/bc/P",
            "platform.getStake",
            json!({"addresses":[id]}),
        )?;
        return uint(&v["staked"])?
            .checked_mul(1_000_000_000)
            .ok_or(INVALID);
    }
    if n.slug == "eth" {
        let host = n.stake_link().ok_or(INVALID)?.1;
        let v = request(
            &format!("https://{host}/eth/v1/beacon/states/finalized/validators/{id}"),
            None,
        )?;
        let r = &v["data"];
        let cred = r["validator"]["withdrawal_credentials"]
            .as_str()
            .ok_or(INVALID)?;
        if r["index"] != id
            || v["execution_optimistic"] == true
            || !["01", "02"]
                .iter()
                .any(|p| cred.eq_ignore_ascii_case(&format!("0x{p}{}{}", "0".repeat(22), &a[2..])))
        {
            return Err("Validator withdrawal address mismatch");
        }
        return match r["status"].as_str() {
            Some("active_ongoing" | "active_exiting" | "active_slashed") => uint(&r["balance"])?
                .checked_mul(1_000_000_000)
                .ok_or(INVALID),
            Some(
                "pending_initialized"
                | "pending_queued"
                | "exited_unslashed"
                | "exited_slashed"
                | "withdrawal_possible"
                | "withdrawal_done",
            ) => Ok(0),
            _ => Err(INVALID),
        };
    }
    let (host, chain) = match n.slug {
        "mon" => (n.host, 143),
        "bsc" => (n.host, 56),
        "pol" => (n.stake_link().ok_or(INVALID)?.1, 1),
        _ => return Err(INVALID),
    };
    if hexnum(&rpc(request, host, "eth_chainId", json!([]))?)? != chain {
        return Err("Wrong network");
    }
    let call = |to: &str, data: &str| {
        let v = rpc(
            request,
            host,
            "eth_call",
            json!([{"to":to,"data":format!("0x{data}")},"latest"]),
        )?;
        v.as_str()
            .and_then(|s| s.strip_prefix("0x"))
            .filter(|s| s.len() % 64 == 0 && s.bytes().all(|c| c.is_ascii_hexdigit()))
            .map(str::to_ascii_lowercase)
            .ok_or(INVALID)
    };
    let owner = format!("{:0>64}", &a[2..]);
    match n.slug {
        "pol" => word(
            &call(
                id,
                &format!("{}{owner}", selector("getTotalStake(address)")),
            )?,
            0,
        ),
        "mon" => monad(&owner, &call),
        "bsc" => bnb(&owner, &call),
        _ => Err(INVALID),
    }
}
fn selector(sig: &str) -> String {
    hex::encode(&sha3::Keccak256::digest(sig.as_bytes())[..4])
}
fn word(data: &str, i: usize) -> Amount {
    u128::from_str_radix(data.get(i * 64..i * 64 + 64).ok_or(INVALID)?, 16).map_err(|_| INVALID)
}
fn monad(owner: &str, call: &Call) -> Amount {
    const STAKING: &str = "0x0000000000000000000000000000000000001000";
    let ids = call(STAKING, &format!("4fd66050{owner}{:064x}", 0))?;
    let count = word(&ids, 3)?;
    if word(&ids, 0)? != 1
        || word(&ids, 2)? != 96
        || count > 16
        || ids.len() != (4 + count as usize) * 64
    {
        return Err(INVALID);
    }
    let mut seen = BTreeSet::new();
    let mut amount = 0u128;
    for i in 0..count as usize {
        let id = u64::try_from(word(&ids, 4 + i)?).map_err(|_| INVALID)?;
        if !seen.insert(id) {
            return Err(INVALID);
        }
        let v = call(STAKING, &format!("573c1ce0{id:064x}{owner}"))?;
        if v.len() != 7 * 64 {
            return Err(INVALID);
        }
        amount = amount.checked_add(word(&v, 0)?).ok_or(INVALID)?;
    }
    Ok(amount)
}

fn bnb(owner: &str, call: &Call) -> Amount {
    // StakeHub returns operator addresses, credit contracts and the validator count.
    let validators = call(
        "0x0000000000000000000000000000000000002002",
        &format!(
            "{}{:064x}{:064x}",
            selector("getValidators(uint256,uint256)"),
            0,
            512
        ),
    )?;
    let count = usize::try_from(word(&validators, 2)?).map_err(|_| INVALID)?;
    if count == 0
        || count > 512
        || word(&validators, 0)? != 96
        || word(&validators, 1)? != 32 * (4 + count as u128)
        || word(&validators, 4 + count)? != count as u128
        || validators.len() != (5 + 2 * count) * 64
    {
        return Err(INVALID);
    }
    // Multicall3 aggregate((address,bytes)[]) reverts if any credit lookup fails.
    let mut seen = BTreeSet::new();
    let mut total = 0u128;
    for start in (0..count).step_by(64) {
        let size = (count - start).min(64);
        let mut data = format!("252dba42{:064x}{size:064x}", 32);
        for i in 0..size {
            data.push_str(&format!("{:064x}", 32 * (size + 5 * i)));
        }
        for i in start..start + size {
            let pos = (5 + count + i) * 64;
            let address = &validators[pos..pos + 64];
            if !address.starts_with("000000000000000000000000") || !seen.insert(address) {
                return Err(INVALID);
            }
            data.push_str(&format!(
                "{address}{:064x}{:064x}{}{owner}{:056x}",
                64,
                36,
                selector("getPooledBNB(address)"),
                0
            ));
        }
        let result = call("0xca11bde05977b3631167028862be2a173976ca11", &data)?;
        if word(&result, 1)? != 64
            || word(&result, 2)? != size as u128
            || result.len() != (3 + 3 * size) * 64
        {
            return Err(INVALID);
        }
        for i in 0..size {
            let pos = 3 + size + 2 * i;
            if word(&result, 3 + i)? != 32 * (size + 2 * i) as u128 || word(&result, pos)? != 32 {
                return Err(INVALID);
            }
            total = total.checked_add(word(&result, pos + 1)?).ok_or(INVALID)?;
        }
    }
    Ok(total)
}
