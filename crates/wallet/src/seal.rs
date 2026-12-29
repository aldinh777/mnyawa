//! Shared authenticated vault envelope. Callers supply fresh random salt and nonce.
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305,
    aead::{Aead, Payload},
};
use zeroize::Zeroizing;
type Result<T> = std::result::Result<T, &'static str>;
const LOCKED: &str = "Cannot unlock. Check password and vault file.";
const STORE: &str = "Cannot create encrypted vault";
const FORMAT: &[u8] = b"Mnyala vault v1";
pub const SIZE: usize = 24 + 33 + 16;

fn cipher(password: &str, salt: &[u8; 16]) -> Result<XChaCha20Poly1305> {
    let mut key = Zeroizing::new([0; 32]);
    let params = Params::new(65536, 3, 1, Some(32)).map_err(|_| LOCKED)?;
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into(password.as_bytes(), salt, &mut *key)
        .map_err(|_| LOCKED)?;
    Ok(XChaCha20Poly1305::new((&*key).into()))
}

pub fn encrypt(entropy: &[u8], password: &str, salt: [u8; 16], nonce: [u8; 24]) -> Result<Vec<u8>> {
    if !(12..=128).contains(&password.len()) || password.trim().is_empty() {
        return Err("Use a password of 12–128 characters");
    }
    if !matches!(entropy.len(), 16 | 20 | 24 | 28 | 32) {
        return Err(LOCKED);
    }
    let mut padded = Zeroizing::new([0u8; 33]);
    padded[0] = entropy.len() as u8;
    padded[1..=entropy.len()].copy_from_slice(entropy);
    let mut encrypted = nonce.to_vec();
    encrypted.extend(
        cipher(password, &salt)?
            .encrypt(
                (&nonce).into(),
                Payload {
                    msg: &*padded,
                    aad: FORMAT,
                },
            )
            .map_err(|_| STORE)?,
    );
    Ok(encrypted)
}
pub fn decrypt(bytes: &[u8], password: &str, salt: [u8; 16]) -> Result<Zeroizing<Vec<u8>>> {
    if bytes.len() != SIZE {
        return Err(LOCKED);
    }
    let nonce: &[u8; 24] = bytes[..24].try_into().map_err(|_| LOCKED)?;
    let mut plain = Zeroizing::new(
        cipher(password, &salt)?
            .decrypt(
                nonce.into(),
                Payload {
                    msg: &bytes[24..],
                    aad: FORMAT,
                },
            )
            .map_err(|_| LOCKED)?,
    );
    let size = usize::from(plain[0]);
    if !matches!(size, 16 | 20 | 24 | 28 | 32) {
        return Err(LOCKED);
    }
    plain.copy_within(1..=size, 0);
    plain.truncate(size);
    Ok(plain)
}
