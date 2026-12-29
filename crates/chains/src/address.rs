use super::{Kind::*, Network};
use bech32::{Bech32, primitives::decode::CheckedHrpstring};
use blake2::Blake2b512;
use data_encoding::{BASE32_NOPAD, BASE64URL_NOPAD};
use sha3::{Digest, Keccak256};

impl Network {
    pub fn validate(&self, a: &str) -> bool {
        if !self.enabled() || !(2..=128).contains(&a.len()) || !a.is_ascii() {
            return false;
        }
        let hex_id = |n: usize| {
            a.len() == n + 2 && a.starts_with("0x") && a[2..].bytes().all(|b| b.is_ascii_hexdigit())
        };
        match self.kind {
            Private => false,
            #[cfg(target_arch = "wasm32")]
            Bitcoin | Blake => {
                bech32::segwit::decode(a).is_ok_and(|(hrp, _, _)| hrp == bech32::hrp::BC)
                    || bs58::decode(a)
                        .with_check(None)
                        .into_vec()
                        .is_ok_and(|bytes| bytes.len() == 21 && matches!(bytes[0], 0 | 5))
            }
            #[cfg(not(target_arch = "wasm32"))]
            Bitcoin | Blake => a
                .parse::<bitcoin::Address<bitcoin::address::NetworkUnchecked>>()
                .is_ok_and(|addr| addr.require_network(bitcoin::Network::Bitcoin).is_ok()),
            Evm(_) | Spot => hex_id(40) && checksum_eth(&a[2..]),
            Sui => hex_id(64),
            Stark => {
                hex_id(64)
                    && a[2..].to_ascii_lowercase().as_str()
                        < "07ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff00"
            }
            Solana => bs58::decode(a).into_vec().is_ok_and(|b| b.len() == 32),
            Near => {
                (2..=64).contains(&a.len())
                    && a.split(['.', '-', '_']).all(|s| {
                        !s.is_empty()
                            && s.bytes()
                                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                    })
            }
            Xrp => bs58::decode(a)
                .with_alphabet(bs58::Alphabet::RIPPLE)
                .with_check(Some(0))
                .into_vec()
                .is_ok_and(|b| b.len() == 21),
            Tron | Doge | Zcash => {
                bs58::decode(a)
                    .with_check(None)
                    .into_vec()
                    .is_ok_and(|b| match self.kind {
                        Tron => b.len() == 21 && b[0] == 65,
                        Doge => b.len() == 21 && matches!(b[0], 30 | 22),
                        _ => b.len() == 22 && b[0] == 0x1c && matches!(b[1], 0xb8 | 0xbd),
                    })
            }
            Tao | Dot => substrate_key(a, matches!(self.kind, Tao)).is_some(),
            Cardano | Inj => CheckedHrpstring::new::<Bech32>(a).is_ok_and(|v| {
                let b: Vec<_> = v.byte_iter().collect();
                if matches!(self.kind, Inj) {
                    return a.starts_with("inj1") && b.len() == 20;
                }
                a.starts_with("addr1")
                    && !b.is_empty()
                    && b[0] & 15 == 1
                    && matches!((b[0] >> 4, b.len()), (0..=3, 57) | (6 | 7, 29))
            }),
            Ton => BASE64URL_NOPAD
                .decode(a.replace('+', "-").replace('/', "_").as_bytes())
                .is_ok_and(|b| {
                    b.len() == 36
                        && matches!(b[0], 0x11 | 0x51)
                        && matches!(b[1], 0 | 255)
                        && crc16(&b[..34]).to_be_bytes() == b[34..]
                }),
            Stellar => BASE32_NOPAD.decode(a.as_bytes()).is_ok_and(|b| {
                b.len() == 35 && b[0] == 48 && crc16(&b[..33]).to_le_bytes() == b[33..]
            }),
            Icp => hex::decode(a)
                .is_ok_and(|b| b.len() == 32 && crc32fast::hash(&b[4..]).to_be_bytes() == b[..4]),
            Kaspa => kaspa(a),
        }
    }
}

fn checksum_eth(a: &str) -> bool {
    if !a.bytes().any(|b| b.is_ascii_uppercase()) || !a.bytes().any(|b| b.is_ascii_lowercase()) {
        return true;
    }
    let hash = hex::encode(Keccak256::digest(a.to_ascii_lowercase()));
    a.bytes()
        .zip(hash.bytes())
        .all(|(b, h)| b.is_ascii_digit() || b.is_ascii_uppercase() == (h >= b'8'))
}

pub(super) fn substrate_key(a: &str, tao: bool) -> Option<Vec<u8>> {
    let b = bs58::decode(a).into_vec().ok()?;
    if b.len() != 35 || b[0] != if tao { 42 } else { 0 } {
        return None;
    }
    let sum = Blake2b512::new()
        .chain_update(b"SS58PRE")
        .chain_update(&b[..33])
        .finalize();
    (b[33..] == sum[..2]).then(|| b[1..33].to_vec())
}

pub(super) fn crc16(b: &[u8]) -> u16 {
    let mut out = 0u16;
    for item in b {
        out ^= u16::from(*item) << 8;
        for _ in 0..8 {
            out = if out & 0x8000 != 0 {
                (out << 1) ^ 0x1021
            } else {
                out << 1
            };
        }
    }
    out
}

// Kaspa uses a 40-bit cashaddr checksum with the kaspa network prefix.
fn kaspa(a: &str) -> bool {
    let Some(payload) = a.strip_prefix("kaspa:") else {
        return false;
    };
    let Some(groups): Option<Vec<_>> = payload
        .bytes()
        .map(|b| {
            b"qpzry9x8gf2tvdw0s3jn54khce6mua7l"
                .iter()
                .position(|c| *c == b)
                .map(|v| v as u8)
        })
        .collect()
    else {
        return false;
    };
    if !matches!(groups.len(), 61 | 63) {
        return false;
    }
    let version = groups[0] << 3 | groups[1] >> 2;
    if !matches!((version, groups.len()), (0 | 8, 61) | (1, 63)) {
        return false;
    }
    kaspa_checksum(groups) == 0
}

fn kaspa_checksum(groups: Vec<u8>) -> u64 {
    let mut sum = 1u64;
    for v in b"kaspa".iter().map(|b| b & 31).chain([0]).chain(groups) {
        let top = sum >> 35;
        sum = ((sum & 0x07ffffffff) << 5) ^ u64::from(v);
        for (i, g) in [
            0x98f2bc8e61,
            0x79b76d99e2,
            0xf33e5fb3c4,
            0xae2eabe2a8,
            0x1e4f43e470,
        ]
        .iter()
        .enumerate()
        {
            if top & (1 << i) != 0 {
                sum ^= g
            }
        }
    }
    sum ^ 1
}

#[cfg(any(not(target_arch = "wasm32"), feature = "browser-derivation"))]
pub(super) fn kaspa_address(key: [u8; 32]) -> String {
    use bech32::ByteIterExt;
    let mut groups: Vec<_> = std::iter::once(0)
        .chain(key)
        .bytes_to_fes()
        .map(|x| x.to_u8())
        .collect();
    let sum = kaspa_checksum([groups.as_slice(), &[0; 8]].concat());
    groups.extend((0..8).rev().map(|i| ((sum >> (5 * i)) & 31) as u8));
    let mut address = String::from("kaspa:");
    address.extend(
        groups
            .into_iter()
            .map(|v| b"qpzry9x8gf2tvdw0s3jn54khce6mua7l"[v as usize] as char),
    );
    address
}

impl Network {
    pub fn same_address(&self, a: &str, b: &str) -> bool {
        match self.kind {
            Evm(_) | Spot | Sui | Stark | Icp => a.eq_ignore_ascii_case(b),
            Bitcoin | Blake if a.to_ascii_lowercase().starts_with("bc1") => {
                a.eq_ignore_ascii_case(b)
            }
            Ton => {
                let decode = |s: &str| {
                    BASE64URL_NOPAD
                        .decode(s.replace('+', "-").replace('/', "_").as_bytes())
                        .ok()
                        .filter(|v| v.len() == 36)
                        .map(|v| v[1..34].to_vec())
                };
                decode(a) == decode(b)
            }
            _ => a == b,
        }
    }
}
