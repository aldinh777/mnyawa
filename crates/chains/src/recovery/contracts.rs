//! Pinned mainnet account templates. Only public deployment parameters are stored.
use super::{INVALID, Network, Result, address};
use crate::Kind;
use crypto_bigint::{Encoding, NonZero, U256};
use sha2::{Digest, Sha256};
use starknet_crypto::{PedersenHasher, get_public_key};
use starknet_types_core::felt::{Felt, NonZeroFelt};
use zeroize::{Zeroize, Zeroizing};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Contract {
    V4R1,
    W5,
    OpenZeppelin,
    Argent,
    Braavos,
}

pub fn contracts(n: &Network) -> &'static [Contract] {
    use Contract::*;
    match n.kind {
        Kind::Ton => &[V4R1, W5],
        Kind::Stark => &[OpenZeppelin, Argent, Braavos],
        _ => &[],
    }
}

impl Contract {
    // This label is also the persistent template identifier. New versions need new IDs.
    pub fn label(self) -> &'static str {
        match self {
            Self::V4R1 => "V4R1",
            Self::W5 => "W5 (V5R1)",
            Self::OpenZeppelin => "OpenZeppelin 1.0.0",
            Self::Argent => "Argent X 5.16.3",
            Self::Braavos => "Braavos 3.37.4",
        }
    }

    pub(super) fn path(self, i: u32) -> String {
        let label = self.label();
        match self {
            Self::V4R1 | Self::W5 => format!("m/44'/607'/{i}' {label}"),
            _ => format!("m/44'/9004'/0'/0/{i} {label}"),
        }
    }
}

// Ordinary TON cells. The code references need only their canonical hash and depth.
pub(super) fn ton(contract: Contract, public: [u8; 32]) -> Result<String> {
    let (wallet, depth, code) = match contract {
        Contract::V4R1 => (
            698983191u32,
            7,
            "64dd54805522c5be8a9db59cea0105ccf0d08786ca79beb8cb79e880a8d7322d",
        ),
        Contract::W5 => (
            0x7fff_ff11,
            6,
            "20834b7b72b112147e1b2fb457b84e74d1a30f04f737d4f62a668e9552d2b72f",
        ),
        _ => return Err(INVALID),
    };
    // seqno=0, wallet ID, key, empty dictionary and cell terminator.
    let mut data = [0u8; 41];
    data[4..8].copy_from_slice(&wallet.to_be_bytes());
    data[8..40].copy_from_slice(&public);
    data[40] = 0x40;
    if contract == Contract::W5 {
        // V5R1 prefixes the data with is_signature_allowed=1.
        let mut carry = 0x80;
        for byte in &mut data {
            let next = *byte << 7;
            *byte = carry | (*byte >> 1);
            carry = next;
        }
    }
    let data_hash = Sha256::new()
        .chain_update([0, 81])
        .chain_update(data)
        .finalize();
    // StateInit bits 00110, then top-up bit. Code and data are the two references.
    let hash = Sha256::new()
        .chain_update([2, 1, 0x34, 0, depth, 0, 0])
        .chain_update(hex::decode(code).map_err(|_| INVALID)?)
        .chain_update(data_hash)
        .finalize();
    let mut friendly = [0u8; 36];
    friendly[0] = 0x51; // Mainnet, non-bounceable, workchain zero.
    friendly[2..34].copy_from_slice(&hash);
    let crc = address::crc16(&friendly[..34]);
    friendly[34..].copy_from_slice(&crc.to_be_bytes());
    Ok(data_encoding::BASE64URL_NOPAD.encode(&friendly))
}

// StarkWare grindKey rejection sampling on the BIP32 child bytes.
fn stark_public(child: &[u8; 32]) -> Result<Felt> {
    let order = NonZero::new(U256::from_be_hex(
        "0800000000000010ffffffffffffffffb781126dcae7b2321e66a241adc64d2f",
    ))
    .unwrap();
    let limit = U256::MAX.wrapping_sub(&U256::MAX.rem(&order));
    for counter in 0..=u8::MAX {
        let mut digest = Sha256::new()
            .chain_update(child)
            .chain_update([counter])
            .finalize();
        let value = Zeroizing::new(U256::from_be_slice(&digest));
        digest.zeroize();
        if *value < limit {
            let scalar = Zeroizing::new(value.rem(&order));
            if *scalar == U256::ZERO {
                return Err(INVALID);
            }
            let bytes = Zeroizing::new(scalar.to_be_bytes());
            let secret = Zeroizing::new(Felt::from_bytes_be(&bytes));
            return Ok(get_public_key(&secret));
        }
    }
    Err(INVALID)
}

fn hash(values: &[Felt]) -> Felt {
    let mut hasher = PedersenHasher::new();
    for &v in values {
        hasher.update(v)
    }
    hasher.finalize()
}

pub(super) fn stark(contract: Contract, child: &[u8; 32]) -> Result<String> {
    let owner = stark_public(child)?;
    // Starkli account templates. Braavos deploys through its base class.
    let (class, calldata) = match contract {
        Contract::OpenZeppelin => (
            "0x05b4b537eaa2399e3aa99c4e2e0208ebd6c71bc1467938cd52c798c601e43564",
            hash(&[owner]),
        ),
        Contract::Argent => (
            "0x036078334509b514626504edc9fb252328d1a240e4e948bef8d0c08dff45927f",
            hash(&[Felt::ZERO, owner, Felt::ONE]),
        ),
        Contract::Braavos => (
            "0x013bfe114fb1cf405bfc3a7f8dbe2d91db146c17521d40dcf57e16d6b59fa8e6",
            hash(&[owner]),
        ),
        _ => return Err(INVALID),
    };
    let address = hash(&[
        Felt::from_bytes_be_slice(b"STARKNET_CONTRACT_ADDRESS"),
        Felt::ZERO,
        owner,
        Felt::from_hex_unchecked(class),
        calldata,
    ]);
    let bound = NonZeroFelt::try_from(Felt::from_hex_unchecked(
        "0x07ffffffffffffffffffffffffffffffffffffffffffffffffffffffffffff00",
    ))
    .map_err(|_| INVALID)?;
    Ok(format!(
        "0x{}",
        hex::encode(address.mod_floor(&bound).to_bytes_be())
    ))
}
