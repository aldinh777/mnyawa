use super::*;
use std::collections::BTreeMap;

fn bytes(v: Value) -> Result<Vec<u8>> {
    hex::decode(
        v.as_str()
            .and_then(|s| s.strip_prefix("0x"))
            .ok_or(INVALID)?,
    )
    .map_err(|_| INVALID)
}

// SCALE compact unsigned integer, including the large-integer form used for DOT.
fn compact(input: &mut &[u8]) -> Amount {
    let first = *input.first().ok_or(INVALID)?;
    let (size, shift) = match first & 3 {
        0 => (1, 2),
        1 => (2, 2),
        2 => (4, 2),
        _ => {
            *input = &input[1..];
            (4 + usize::from(first >> 2), 0)
        }
    };
    let (encoded, rest) = input.split_at_checked(size).ok_or(INVALID)?;
    let mut buf = [0; 16];
    buf.get_mut(..size).ok_or(INVALID)?.copy_from_slice(encoded);
    *input = rest;
    Ok(u128::from_le_bytes(buf) >> shift)
}

pub(super) fn stake(n: &Network, a: &str, request: &Request) -> Amount {
    let key = substrate_key(a, n.slug == "tao").ok_or(INVALID)?;
    if n.slug == "dot" {
        // Asset Hub Staking.Ledger, Blake2_128Concat, self-controlled stash.
        let path = format!(
            "0x5f3e4907f716ac89b6347d15ececedca422adb579f1dbf4f3886c5cfa3bb8cc4{}{}",
            hex::encode(Blake2b::<U16>::digest(&key)),
            hex::encode(&key)
        );
        let v = rpc(request, n.host, "state_getStorage", json!([path]))?;
        if v.is_null() {
            return Ok(0);
        }
        let ledger = bytes(v)?;
        let mut input = ledger.strip_prefix(key.as_slice()).ok_or(INVALID)?;
        let total = compact(&mut input)?;
        let active = compact(&mut input)?;
        return (active <= total).then_some(active).ok_or(INVALID);
    }
    let call = |name: &str, arg: &[u8]| {
        bytes(rpc(
            request,
            n.host,
            "state_call",
            json!([name, format!("0x{}", hex::encode(arg))]),
        )?)
    };
    let data = call("StakeInfoRuntimeApi_get_stake_info_for_coldkey", &key)?;
    let mut input = data.as_slice();
    let mut stakes = BTreeMap::<u16, u128>::new();
    let mut seen = BTreeSet::new();
    for _ in 0..compact(&mut input)? {
        let (hotkey, rest) = input.split_at_checked(32).ok_or(INVALID)?;
        input = rest.strip_prefix(key.as_slice()).ok_or(INVALID)?;
        let subnet = u16::try_from(compact(&mut input)?).map_err(|_| INVALID)?;
        if !seen.insert((subnet, hotkey)) {
            return Err(INVALID);
        }
        let amount = stakes.entry(subnet).or_default();
        *amount = amount.checked_add(compact(&mut input)?).ok_or(INVALID)?;
        for _ in 0..4 {
            compact(&mut input)?;
        } // locked, emission, TAO emission, drain
        if !matches!(input.first(), Some(0 | 1)) {
            return Err(INVALID);
        }
        input = &input[1..];
    }
    if !input.is_empty() || stakes.len() > 16 {
        return Err(INVALID);
    }
    stakes.into_iter().try_fold(0u128, |sum, (net, stake)| {
        let value = if net == 0 {
            stake
        } else {
            let price = call("SwapRuntimeApi_current_alpha_price", &net.to_le_bytes())?;
            let rao = u64::from_le_bytes(price.try_into().map_err(|_| INVALID)?);
            stake.checked_mul(u128::from(rao)).ok_or(INVALID)? / 1_000_000_000
        };
        sum.checked_add(value).ok_or(INVALID)
    })
}
