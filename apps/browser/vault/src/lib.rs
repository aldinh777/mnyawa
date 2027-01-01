#![cfg(any(target_arch = "wasm32", test))]
//! One operation per dedicated worker. Secret inputs never use the portfolio JSON bridge.
#[cfg(target_arch = "wasm32")]
mod monero;
use bip39::Mnemonic;
use mnyawa_chains::{NETWORKS, recovery};
use mnyawa_wallet::seal;
use serde_json::{Value, json};
use zeroize::Zeroizing;

type Buffer = Zeroizing<Vec<u8>>;
type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "Cannot open this seed wallet. Check the password and saved data.";

fn unlock(record: &[u8], password: &str) -> Result<Buffer> {
    if record.len() != 17 + seal::SIZE || record[0] != 1 {
        return Err(INVALID);
    }
    let salt = record[1..17].try_into().map_err(|_| INVALID)?;
    seal::decrypt(&record[17..], password, salt).map_err(|_| INVALID)
}

fn words(entropy: &[u8]) -> Result<Buffer> {
    let mnemonic = Mnemonic::from_entropy(entropy).map_err(|_| INVALID)?;
    Ok(Zeroizing::new(mnemonic.to_string().into_bytes()))
}

fn run(op: u32, fields: &[Buffer; 5]) -> Result<Buffer> {
    let [pass, phrase, record, random, public] = fields;
    let password = std::str::from_utf8(pass).map_err(|_| INVALID)?;
    let parse = || recovery::entropy(std::str::from_utf8(phrase).map_err(|_| INVALID)?);
    match op {
        #[cfg(target_arch = "wasm32")]
        9..=14 => monero::execute(op, fields),
        1 | 2 => {
            if !record.is_empty() {
                drop(unlock(record, password)?);
            }
            let random: &[u8; 56] = random.as_slice().try_into().map_err(|_| INVALID)?;
            let salt: [u8; 16] = random[..16].try_into().map_err(|_| INVALID)?;
            let nonce = random[16..40].try_into().map_err(|_| INVALID)?;
            let entropy = if op == 1 {
                Zeroizing::new(random[40..].to_vec())
            } else {
                parse()?
            };
            let encrypted = seal::encrypt(&entropy, password, salt, nonce)?;
            let mut output = Zeroizing::new(Vec::with_capacity(384));
            output.push(1);
            output.extend(salt);
            output.extend(encrypted);
            if op == 1 {
                output.extend_from_slice(&words(&entropy)?);
            } else {
                let targets = recovery::candidates(&entropy)?
                    .into_iter()
                    .map(|c| json!({"network":c.network.slug,"address":c.address,"path":c.path}))
                    .collect::<Vec<_>>();
                serde_json::to_writer(&mut *output, &targets).map_err(|_| INVALID)?;
            }
            Ok(output)
        }
        3 => {
            let positions: [usize; 3] = serde_json::from_slice(public).map_err(|_| INVALID)?;
            for (i, position) in positions.iter().enumerate() {
                if !(1..=12).contains(position) || positions[..i].contains(position) {
                    return Err(INVALID);
                }
            }
            let original = unlock(record, password)?;
            let mnemonic = Mnemonic::from_entropy(&original).map_err(|_| INVALID)?;
            let answers = std::str::from_utf8(phrase).map_err(|_| INVALID)?;
            let expected = positions.map(|n| mnemonic.words().nth(n - 1));
            if !answers.split_whitespace().map(Some).eq(expected) {
                return Err("Backup does not match. Check the word numbers.");
            }
            Ok(Buffer::default())
        }
        4 => words(&unlock(record, password)?),
        5 => {
            drop(unlock(record, password)?);
            Ok(Buffer::default())
        }
        6 | 7 => {
            let data: Value = serde_json::from_slice(public).map_err(|_| INVALID)?;
            let network = NETWORKS
                .iter()
                .find(|n| n.slug == data["network"] && n.enabled())
                .ok_or(INVALID)?;
            let contracts = recovery::contracts(network);
            let result = if op == 7 {
                json!(contracts.iter().map(|c| c.label()).collect::<Vec<_>>())
            } else {
                let saved = data["saved"]
                    .as_array()
                    .ok_or(INVALID)?
                    .iter()
                    .map(|a| a.as_str().filter(|v| network.validate(v)).ok_or(INVALID))
                    .collect::<Result<Vec<_>>>()?;
                let contract = contracts
                    .iter()
                    .find(|c| c.label() == data["contract"])
                    .copied();
                let candidate = recovery::next_receiving(
                    &unlock(record, password)?,
                    network,
                    &saved,
                    contract,
                )?;
                json!({"address":candidate.address,"path":candidate.path})
            };
            Ok(Zeroizing::new(result.to_string().into_bytes()))
        }
        8 => Ok(Zeroizing::new(
            bip39::Language::English.word_list().join(" ").into_bytes(),
        )),
        _ => Err(INVALID),
    }
}

#[cfg(target_arch = "wasm32")]
mod abi {
    use super::*;
    use std::cell::RefCell;
    thread_local! {
        static INPUT:RefCell<[Buffer;5]>=RefCell::new(Default::default());
        static OUTPUT:RefCell<Buffer>=RefCell::new(Buffer::default());
    }
    // SAFETY: Unique exports in a standalone module. Rust owns all allocations.
    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    pub extern "C" fn field(slot: usize, len: usize) -> *mut u8 {
        INPUT.with_borrow_mut(|input| {
            input[slot].resize(len, 0);
            input[slot].as_mut_ptr()
        })
    }
    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    pub extern "C" fn execute(op: u32) -> i32 {
        let input = INPUT.take();
        let (out, sign) = match run(op, &input) {
            Ok(out) => (out, 1),
            Err(e) => (Zeroizing::new(e.as_bytes().to_vec()), -1),
        };
        let len = out.len() as i32;
        OUTPUT.set(out);
        len * sign
    }
    #[allow(unsafe_code)]
    #[unsafe(no_mangle)]
    pub extern "C" fn result() -> *const u8 {
        OUTPUT.with_borrow(|v| v.as_ptr())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn envelope_round_trip_and_rejection() {
        let mut fields: [Buffer; 5] = Default::default();
        fields[0] = Zeroizing::new(vec![b'x'; 16]);
        fields[3] = Zeroizing::new(vec![42; 56]);
        let fresh = run(1, &fields).unwrap();
        fields[2].extend_from_slice(&fresh[..90]);
        fields[4].extend_from_slice(b"[12,1,7]");
        for n in [12, 1, 7] {
            let word = fresh[90..].split(|b| *b == b' ').nth(n - 1).unwrap();
            fields[1].extend_from_slice(word);
            fields[1].push(b' ');
        }
        assert!(run(3, &fields).is_ok());
        let entropy = unlock(&fields[2], std::str::from_utf8(&fields[0]).unwrap()).unwrap();
        assert!(entropy.as_slice() == [42; 16]);
        fields[0][0] = b'y';
        assert!(run(4, &fields).is_err());
        fields[0][0] = b'x';
        fields[2][45] ^= 1;
        assert!(run(5, &fields).is_err());
        assert!(run(2, &fields).is_err());
    }
}
