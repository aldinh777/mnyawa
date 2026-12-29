//! Local derivation only. A candidate never contains a private key.
mod contracts;
use super::{Kind::*, NETWORKS, Network, address};
use bip39::{Language, Mnemonic};
use bitcoin::{
    Address, CompressedPublicKey,
    Network::Bitcoin as Mainnet,
    bip32::{DerivationPath, Xpriv},
    hashes::{Hash, hash160},
    secp256k1::{Message, Secp256k1, SecretKey},
};
use blake2::{
    Blake2b, Blake2b512,
    digest::consts::{U28, U32},
};
pub use contracts::{Contract, contracts};
use ed25519_bip32::{DerivationScheme::V2, XPrv};
use ed25519_dalek::{Signer, SigningKey};
use hmac::{Hmac, Mac};
use schnorrkel::{ExpansionMode::Ed25519, derive::ChainCode};
use sha2::{Digest, Sha224, Sha256, Sha512};
use sha3::Keccak256;
use zeroize::{Zeroize, Zeroizing};

type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "Cannot derive address";
const HARD: u32 = 1 << 31;
const SCAN_INDEX: u32 = 0;

#[derive(Clone)]
pub struct Candidate {
    pub network: &'static Network,
    pub address: String,
    pub path: String,
}

pub fn entropy(words: &str) -> Result<Zeroizing<Vec<u8>>> {
    let mnemonic = Mnemonic::parse_in_normalized(Language::English, words)
        .map_err(|_| "Check the English words, length and checksum")?;
    Ok(Zeroizing::new(mnemonic.to_entropy()))
}

fn paths(n: &Network, i: u32) -> Vec<String> {
    let utxo = |coin| {
        (0..2)
            .map(|role| format!("m/44'/{coin}'/0'/{role}/{i}"))
            .collect()
    };
    match n.kind {
        Bitcoin | Blake => [44, 49, 84, 86]
            .into_iter()
            .flat_map(|purpose| (0..2).map(move |role| format!("m/{purpose}'/0'/0'/{role}/{i}")))
            .collect(),
        Evm(_) | Spot | Inj => vec![format!("m/44'/60'/0'/0/{i}")],
        Doge => utxo(3),
        Zcash => utxo(133),
        Kaspa => utxo(111111),
        Cardano => (0..2)
            .map(|role| format!("m/1852'/1815'/0'/{role}/{i}"))
            .collect(),
        Tron => vec![format!("m/44'/195'/0'/0/{i}")],
        Xrp => vec![format!("m/44'/144'/{i}'/0/0")],
        Icp => vec![format!("m/44'/223'/0'/0/{i}")],
        Solana => vec![format!("m/44'/501'/{i}'/0'")],
        Sui => vec![format!("m/44'/784'/{i}'/0'/0'")],
        Near => vec![format!("m/44'/397'/{i}'")],
        Stellar => vec![format!("m/44'/148'/{i}'")],
        Dot | Tao => vec![if i == 0 {
            "root".into()
        } else {
            format!("//{}", i - 1)
        }],
        Stark | Ton => contracts(n).iter().map(|c| c.path(i)).collect(),
        Private => vec![],
    }
}

pub fn candidates(entropy: &[u8]) -> Result<Vec<Candidate>> {
    let roots = Roots::new(entropy)?;
    let mut out = vec![];
    for n in NETWORKS {
        for path in paths(n, SCAN_INDEX) {
            let (address, _) = roots.derive(n, &path)?;
            if !n.validate(&address) {
                return Err(INVALID);
            }
            out.push(Candidate {
                network: n,
                address,
                path,
            });
        }
    }
    Ok(out)
}

struct Roots<'a> {
    entropy: &'a [u8],
    seed: Zeroizing<[u8; 64]>,
    secp: Secp256k1<bitcoin::secp256k1::All>,
    cardano: XPrv,
}

enum Key {
    Contract,
    Secp(SecretKey),
    Ed(SigningKey),
    Sr(schnorrkel::Keypair),
    Ada(XPrv),
}

impl Drop for Key {
    fn drop(&mut self) {
        if let Self::Secp(key) = self {
            key.non_secure_erase()
        }
    }
}

impl<'a> Roots<'a> {
    fn new(entropy: &'a [u8]) -> Result<Self> {
        let mnemonic = Mnemonic::from_entropy(entropy).map_err(|_| INVALID)?;
        let seed = Zeroizing::new(mnemonic.to_seed_normalized(""));
        let mut bytes = Zeroizing::new([0; 96]);
        pbkdf2::pbkdf2_hmac::<Sha512>(b"", entropy, 4096, &mut *bytes);
        Ok(Self {
            entropy,
            seed,
            secp: Secp256k1::new(),
            cardano: XPrv::normalize_bytes_force3rd(*bytes),
        })
    }

    fn derive(&self, n: &Network, path: &str) -> Result<(String, Key)> {
        if matches!(n.kind, Dot | Tao) {
            let mut mini =
                substrate_bip39::mini_secret_from_entropy(self.entropy, "").map_err(|_| INVALID)?;
            if let Some(index) = path.strip_prefix("//") {
                let mut code = [0; 32];
                code[..8]
                    .copy_from_slice(&index.parse::<u64>().map_err(|_| INVALID)?.to_le_bytes());
                mini = mini
                    .hard_derive_mini_secret_key(Some(ChainCode(code)), [], Ed25519)
                    .0;
            }
            let pair = mini.expand_to_keypair(Ed25519);
            let mut bytes = vec![if matches!(n.kind, Tao) { 42 } else { 0 }];
            bytes.extend(pair.public.to_bytes());
            let checksum = Blake2b512::new()
                .chain_update(b"SS58PRE")
                .chain_update(&bytes)
                .finalize();
            bytes.extend(&checksum[..2]);
            return Ok((bs58::encode(bytes).into_string(), Key::Sr(pair)));
        }
        let (base, contract) = match path.split_once(' ') {
            Some((base, label)) => (
                base,
                Some(
                    contracts(n)
                        .iter()
                        .copied()
                        .find(|c| c.label() == label)
                        .ok_or(INVALID)?,
                ),
            ),
            None => (path, None),
        };
        let parsed = base.parse::<DerivationPath>().map_err(|_| INVALID)?;
        if matches!(n.kind, Ton) {
            let public = slip10(&self.seed, &parsed)?.verifying_key().to_bytes();
            return Ok((
                contracts::ton(contract.ok_or(INVALID)?, public)?,
                Key::Contract,
            ));
        }
        if matches!(n.kind, Cardano) {
            let account = self
                .cardano
                .derive(V2, HARD + 1852)
                .derive(V2, HARD + 1815)
                .derive(V2, HARD);
            let payment = account
                .derive(V2, parsed[3].into())
                .derive(V2, parsed[4].into());
            let stake = account.derive(V2, 2).derive(V2, 0);
            let mut bytes = vec![1];
            for key in [&payment, &stake] {
                bytes.extend(Blake2b::<U28>::digest(key.public().public_key()));
            }
            return Ok((bech("addr", &bytes)?, Key::Ada(payment)));
        }
        if matches!(n.kind, Solana | Sui | Near | Stellar) {
            let key = slip10(&self.seed, &parsed)?;
            let pk = key.verifying_key().to_bytes();
            let address = match n.kind {
                Solana => bs58::encode(pk).into_string(),
                Near => hex::encode(pk),
                Sui => format!(
                    "0x{}",
                    hex::encode(
                        Blake2b::<U32>::new()
                            .chain_update([0])
                            .chain_update(pk)
                            .finalize()
                    )
                ),
                Stellar => {
                    let mut bytes = vec![48];
                    bytes.extend(pk);
                    bytes.extend(address::crc16(&bytes).to_le_bytes());
                    data_encoding::BASE32_NOPAD.encode(&bytes)
                }
                _ => return Err(INVALID),
            };
            return Ok((address, Key::Ed(key)));
        }
        let mut master = Xpriv::new_master(Mainnet, &*self.seed).map_err(|_| INVALID)?;
        let derived = master.derive_priv(&self.secp, &parsed);
        master.private_key.non_secure_erase();
        let mut secret = derived.map_err(|_| INVALID)?.private_key;
        if matches!(n.kind, Stark) {
            let child = Zeroizing::new(secret.secret_bytes());
            secret.non_secure_erase();
            return Ok((
                contracts::stark(contract.ok_or(INVALID)?, &child)?,
                Key::Contract,
            ));
        }
        let pk = secret.public_key(&self.secp);
        let hash = hash160::Hash::hash(&pk.serialize()).to_byte_array();
        let eth = Keccak256::digest(&pk.serialize_uncompressed()[1..]);
        let checked = |prefix: &[u8], payload: &[u8]| {
            bs58::encode([prefix, payload].concat())
                .with_check()
                .into_string()
        };
        let address = match n.kind {
            Evm(_) | Spot => format!("0x{}", hex::encode(&eth[12..])),
            Inj => bech("inj", &eth[12..])?,
            Tron => checked(&[65], &eth[12..]),
            Xrp => bs58::encode(hash)
                .with_alphabet(bs58::Alphabet::RIPPLE)
                .with_check_version(0)
                .into_string(),
            Doge => checked(&[30], &hash),
            Zcash => checked(&[0x1c, 0xb8], &hash),
            Kaspa => address::kaspa_address(pk.x_only_public_key().0.serialize()),
            Icp => icp(&pk.serialize_uncompressed()),
            Bitcoin | Blake => match u32::from(parsed[0]) - HARD {
                44 => Address::p2pkh(CompressedPublicKey(pk), Mainnet),
                49 => Address::p2shwpkh(&CompressedPublicKey(pk), Mainnet),
                84 => Address::p2wpkh(&CompressedPublicKey(pk), Mainnet),
                86 => Address::p2tr(&self.secp, pk.x_only_public_key().0, None, Mainnet),
                _ => return Err(INVALID),
            }
            .to_string(),
            _ => return Err(INVALID),
        };
        Ok((address, Key::Secp(secret)))
    }
}

fn bech(prefix: &str, bytes: &[u8]) -> Result<String> {
    bech32::encode::<bech32::Bech32>(bech32::Hrp::parse(prefix).map_err(|_| INVALID)?, bytes)
        .map_err(|_| INVALID)
}

fn icp(pk: &[u8]) -> String {
    // DER SubjectPublicKeyInfo for an uncompressed secp256k1 key.
    let der = hex::decode("3056301006072a8648ce3d020106052b8104000a034200").unwrap();
    let principal = Sha224::new().chain_update(der).chain_update(pk).finalize();
    let hash = Sha224::new()
        .chain_update(b"\x0Aaccount-id")
        .chain_update(principal)
        .chain_update([2])
        .chain_update([0; 32])
        .finalize();
    format!("{:08x}{}", crc32fast::hash(&hash), hex::encode(hash))
}

fn slip10(seed: &[u8; 64], path: &DerivationPath) -> Result<SigningKey> {
    let mut mac = Hmac::<Sha512>::new_from_slice(b"ed25519 seed").map_err(|_| INVALID)?;
    mac.update(seed);
    let mut state = mac.finalize().into_bytes();
    for child in path {
        if !child.is_hardened() {
            return Err(INVALID);
        }
        let mut mac = Hmac::<Sha512>::new_from_slice(&state[32..]).map_err(|_| INVALID)?;
        mac.update(&[0]);
        mac.update(&state[..32]);
        mac.update(&u32::from(*child).to_be_bytes());
        state.zeroize();
        state = mac.finalize().into_bytes();
    }
    let key = SigningKey::try_from(&state[..32]).map_err(|_| INVALID);
    state.zeroize();
    key
}

pub fn valid_path(n: &Network, path: &str) -> bool {
    if path.len() > 64 {
        return false;
    }
    let index = match n.kind {
        Dot | Tao if path == "root" => Some(0),
        Dot | Tao => path
            .strip_prefix("//")
            .and_then(|s| s.parse::<u32>().ok())
            .and_then(|v| v.checked_add(1)),
        _ => {
            let position = match n.kind {
                Xrp | Solana | Sui | Near | Stellar | Ton => 3,
                _ => 5,
            };
            path.split(' ')
                .next()
                .unwrap_or_default()
                .split('/')
                .nth(position)
                .and_then(|s| s.trim_end_matches('\'').parse::<u32>().ok())
        }
    };
    index.is_some_and(|i| i < HARD && paths(n, i).iter().any(|p| p == path))
}

pub fn supports_derivation(n: &Network) -> bool {
    !paths(n, 0).is_empty()
}

pub fn next_receiving(
    entropy: &[u8],
    n: &'static Network,
    saved: &[&str],
    contract: Option<Contract>,
) -> Result<Candidate> {
    match contract {
        Some(c) if !contracts(n).contains(&c) => return Err(INVALID),
        None if !contracts(n).is_empty() => return Err("Select a wallet contract"),
        _ => {}
    }
    let roots = Roots::new(entropy)?;
    for i in 0..=saved.len() {
        let i = u32::try_from(i).ok().filter(|i| *i < HARD).ok_or(INVALID)?;
        let path = match n.kind {
            Ton | Stark => contract.ok_or(INVALID)?.path(i),
            Bitcoin | Blake => format!("m/84'/0'/0'/0/{i}"),
            _ => paths(n, i).into_iter().next().ok_or(INVALID)?,
        };
        let (address, _) = roots.derive(n, &path)?;
        if !n.validate(&address) {
            return Err(INVALID);
        }
        if !saved.iter().any(|old| n.same_address(&address, old)) {
            return Ok(Candidate {
                network: n,
                address,
                path,
            });
        }
    }
    Err(INVALID)
}

pub struct Proof {
    pub algorithm: &'static str,
    pub public_key: String,
    pub signature: String,
}

impl Candidate {
    pub fn contract(&self) -> Option<Contract> {
        let (_, label) = self.path.split_once(' ')?;
        contracts(self.network)
            .iter()
            .copied()
            .find(|c| c.label() == label)
    }

    pub fn statement(&self, challenge: &str) -> Result<String> {
        if !(8..=32).contains(&challenge.len())
            || !challenge.bytes().all(|c| c.is_ascii_alphanumeric())
        {
            return Err("Use 8–32 letters or digits for the challenge");
        }
        Ok(format!(
            "Mnyala ownership proof v1\n{}\n{}\n{}",
            self.network.slug, self.address, challenge
        ))
    }

    pub fn prove(&self, entropy: &[u8], challenge: &str) -> Result<Proof> {
        if !contracts(self.network).is_empty() {
            return Err("Contract proofs unavailable");
        }
        let statement = self.statement(challenge)?;
        if !valid_path(self.network, &self.path) {
            return Err(INVALID);
        }
        let roots = Roots::new(entropy)?;
        let (address, key) = roots.derive(self.network, &self.path)?;
        if address != self.address {
            return Err("Vault does not match the reviewed address");
        }
        let bytes = statement.as_bytes();
        let (algorithm, public_key, signature) = match &key {
            Key::Contract => return Err(INVALID),
            Key::Secp(sk) => {
                let msg = Message::from_digest(Sha256::digest(bytes).into());
                let sig = roots.secp.sign_ecdsa(&msg, sk);
                (
                    "secp256k1 ECDSA SHA256",
                    hex::encode(sk.public_key(&roots.secp).serialize()),
                    hex::encode(sig.serialize_compact()),
                )
            }
            Key::Ed(sk) => (
                "Ed25519",
                hex::encode(sk.verifying_key().to_bytes()),
                hex::encode(sk.sign(bytes).to_bytes()),
            ),
            Key::Ada(sk) => (
                "Ed25519 payment",
                hex::encode(sk.public().public_key()),
                hex::encode(sk.sign::<()>(bytes).as_ref()),
            ),
            Key::Sr(pair) => (
                "sr25519 context mnyawa",
                hex::encode(pair.public.to_bytes()),
                hex::encode(pair.sign_simple(b"mnyawa", bytes).to_bytes()),
            ),
        };
        Ok(Proof {
            algorithm,
            public_key,
            signature,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_lengths_and_checksum() {
        for size in [16, 20, 24, 28, 32] {
            let data = Zeroizing::new(vec![0; size]);
            let words = Zeroizing::new(Mnemonic::from_entropy(&data).unwrap().to_string());
            assert_eq!(words.split_whitespace().count(), size * 3 / 4);
            assert!(entropy(&words).unwrap().as_slice() == data.as_slice());
            let mut bad = Zeroizing::new(words.split_whitespace().next().unwrap().to_owned());
            bad.push(' ');
            let invalid = Zeroizing::new(bad.repeat(size * 3 / 4));
            assert!(entropy(&invalid).is_err());
        }
        assert!(entropy("invalid").is_err());
    }

    #[test]
    fn contract_vectors_and_independent_receiving_indices() {
        // Synthetic zero entropy. TON Core with TonWeb V4R1 and TON SDK W5,
        // @scure/bip32 + @scure/starknet with Starknet.js address calculation.
        let data = [0; 16];
        let list = candidates(&data).unwrap();
        for (slug, contract, first, second) in [
            (
                "ton",
                Contract::V4R1,
                "UQBv0OqRtJetBqB732sLfG92scgVZDOPk0C4OHVPTYcqUe1G",
                "UQDgS9CKjnQbtEi8Xop7mGmUa4nuQN-amnAwWJzd62uAEmty",
            ),
            (
                "ton",
                Contract::W5,
                "UQBHyu-oZVDHRYQ1-rKlGqpHy5yAqanPBirEQNMNOmfHLtaT",
                "UQAockb65N9NqreZHrYfhipG94Q_gZYTBkV0mvaopLEEzOgi",
            ),
            (
                "strk",
                Contract::OpenZeppelin,
                "0x0125ed61bca4741c31b567501fdf0527ffbfc7965b7271a8be78a9ad0042d6df",
                "0x07655b0077fe0b3ade917d4f02d2f9081e823fb383b0da45f3aa3054e2fa5ab0",
            ),
            (
                "strk",
                Contract::Argent,
                "0x013c12418f1c9f3a0ffe29c749636e589ed8019ceb2b2a6556f668bcf847e509",
                "0x0788c0e048083e60bb39d9b2ca5f879cd76f1f4255bfe12e774d590b198c09cf",
            ),
            (
                "strk",
                Contract::Braavos,
                "0x0040fa216b227ce6e2ad4b61dd519975b64e46fe6980d2b3270f60fa291c38c3",
                "0x04bdbdf19c2c6a564b0e9eba3dbdca71e577a1c16e86ee5030ef1a9363a4d92f",
            ),
        ] {
            let n = NETWORKS.iter().find(|n| n.slug == slug).unwrap();
            let c = list
                .iter()
                .find(|c| c.network.slug == slug && c.contract() == Some(contract))
                .unwrap();
            assert_eq!(c.address, first);
            assert!(c.prove(&data, "challenge").is_err());
            let next = next_receiving(&data, n, &[first], Some(contract)).unwrap();
            assert_eq!(next.address, second);
            assert!(valid_path(n, &next.path));
            assert!(!valid_path(n, &format!("{} extra", next.path)));
            assert!(!valid_path(n, next.path.split_once(' ').unwrap().0));
            assert!(next_receiving(&data, n, &[], None).is_err());
        }
    }

    #[test]
    fn public_vectors_and_proof_binding() {
        let data = Zeroizing::new([0; 16]);
        let list = candidates(&*data).unwrap();
        let mut unique = std::collections::HashSet::new();
        let mut networks = std::collections::HashSet::new();
        for c in &list {
            assert!(unique.insert((c.network.slug, &c.address)));
            networks.insert(c.network.slug);
            assert!(valid_path(c.network, &c.path));
        }
        assert_eq!(networks.len(), 30);
        assert_eq!(list.len(), 51);
        assert!(list.iter().all(|c| paths(c.network, 0).contains(&c.path)));
        let fifth = "m/44'/60'/0'/0/4";
        assert!(!list.iter().any(|c| c.path == fifth));
        let find = |slug: &str, path: &str| {
            list.iter()
                .find(|c| c.network.slug == slug && c.path == path)
                .unwrap()
        };
        assert!(
            find("btc", "m/84'/0'/0'/0/0").address == "bc1qcr8te4kr609gcawutmrza0j4xv80jy8z306fyu"
        );
        assert!(find("btc", "m/44'/0'/0'/0/0").address == "1LqBGSKuX5yYUonjxT5qGfpUsXKYYWeabA");
        let eth = find("eth", "m/44'/60'/0'/0/0");
        assert!(eth.address == "0x9858effd232b4033e47d90003d41ec34ecaeda94");
        assert!(valid_path(eth.network, fifth));
        let challenge = "publicTest";
        let proof = eth.prove(&*data, challenge).unwrap();
        let pk = bitcoin::secp256k1::PublicKey::from_slice(&hex::decode(proof.public_key).unwrap())
            .unwrap();
        let sig = bitcoin::secp256k1::ecdsa::Signature::from_compact(
            &hex::decode(proof.signature).unwrap(),
        )
        .unwrap();
        for c in [challenge, "different"] {
            let msg = Message::from_digest(Sha256::digest(eth.statement(c).unwrap()).into());
            assert_eq!(
                Secp256k1::verification_only()
                    .verify_ecdsa(&msg, &sig, &pk)
                    .is_ok(),
                c == challenge
            );
        }
        let mut wrong = eth.clone();
        wrong.path = "m/44'/60'/0'/0/1".into();
        assert!(wrong.prove(&*data, challenge).is_err());
        assert!(eth.prove(&*data, "untrusted\ntext").is_err());
        for slug in ["ada", "sol", "dot"] {
            let c = list.iter().find(|c| c.network.slug == slug).unwrap();
            let proof = c.prove(&*data, challenge).unwrap();
            let message = c.statement(challenge).unwrap();
            let pk = hex::decode(proof.public_key).unwrap();
            let sig = hex::decode(proof.signature).unwrap();
            if slug == "dot" {
                schnorrkel::PublicKey::from_bytes(&pk)
                    .unwrap()
                    .verify_simple(
                        b"mnyawa",
                        message.as_bytes(),
                        &schnorrkel::Signature::from_bytes(&sig).unwrap(),
                    )
                    .unwrap();
            } else {
                ed25519_dalek::VerifyingKey::try_from(pk.as_slice())
                    .unwrap()
                    .verify_strict(
                        message.as_bytes(),
                        &ed25519_dalek::Signature::from_slice(&sig).unwrap(),
                    )
                    .unwrap();
            }
        }
    }
}
