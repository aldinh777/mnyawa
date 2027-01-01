//! Worker-local scan session. No key material or plaintext checkpoint crosses the ABI.
use super::*;
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305,
    aead::{Aead, Payload},
};
use mnyawa_chains::monero::{BrowserScan, Keys, NODE, PATH, State};
use sha3::{Digest, Sha3_256};
use std::cell::RefCell;

const DAMAGED: &str = "Cannot authenticate Monero progress. Restart from a restore height.";
struct Session {
    scan: BrowserScan,
    cipher: XChaCha20Poly1305,
    address: String,
}
thread_local! {static SESSION: RefCell<Option<Session>> = const {RefCell::new(None)};}

impl Session {
    fn start(fields: &[Buffer; 5]) -> Result<Self> {
        let [pass, checkpoint, record, _, options] = fields;
        let entropy = unlock(record, std::str::from_utf8(pass).map_err(|_| INVALID)?)?;
        let opts: Value = serde_json::from_slice(options).map_err(|_| INVALID)?;
        let keys = Keys::cake(&entropy)?;
        let address = keys.address();
        if !opts["address"].is_null() && opts["address"] != address {
            return Err("Monero address does not match this wallet.");
        }
        let key = Zeroizing::new(<[u8; 32]>::from(
            Sha3_256::new()
                .chain_update(b"Mnyala browser Monero mainnet scan v1")
                .chain_update(&record[1..17])
                .chain_update(&*entropy)
                .finalize(),
        ));
        let cipher = XChaCha20Poly1305::new((&*key).into());
        let state = if opts["restore"].is_null() {
            let (nonce, msg) = checkpoint.split_at_checked(24).ok_or(DAMAGED)?;
            let plain = Zeroizing::new(
                cipher
                    .decrypt(
                        nonce.try_into().map_err(|_| DAMAGED)?,
                        Payload {
                            msg,
                            aad: address.as_bytes(),
                        },
                    )
                    .map_err(|_| DAMAGED)?,
            );
            serde_json::from_slice(&plain).map_err(|_| DAMAGED)?
        } else {
            let height = opts["restore"]
                .as_u64()
                .filter(|h| *h < 500_000_000)
                .ok_or("Invalid restore height.")?;
            State::new(height)
        };
        Ok(Self {
            scan: BrowserScan::new(keys, state)?,
            cipher,
            address,
        })
    }

    fn checkpoint(&self, nonce: &[u8]) -> Result<Buffer> {
        let bytes = Zeroizing::new(serde_json::to_vec(&self.scan.state).map_err(|_| DAMAGED)?);
        let mut out = Zeroizing::new(nonce.to_vec());
        out.extend(
            self.cipher
                .encrypt(
                    nonce.try_into().map_err(|_| DAMAGED)?,
                    Payload {
                        msg: &bytes,
                        aad: self.address.as_bytes(),
                    },
                )
                .map_err(|_| DAMAGED)?,
        );
        Ok(out)
    }
}

pub fn execute(op: u32, fields: &[Buffer; 5]) -> Result<Buffer> {
    SESSION.with_borrow_mut(|slot| {
        if op == 9 {
            *slot = Some(Session::start(fields)?);
        }
        let session = slot.as_mut().ok_or(INVALID)?;
        let scan = &mut session.scan;
        let bytes = &fields[4];
        let mut balance = None;
        match op {
            9 => {}
            10 => balance = scan.sync(bytes)?.map(|v| v.to_string()),
            11 => {
                return Ok(Zeroizing::new(
                    scan.request(u64::from(*bytes.first().ok_or(INVALID)?))?,
                ));
            }
            12 => scan.accept(bytes)?,
            13 => scan.step()?,
            14 => return session.checkpoint(&fields[3]),
            _ => return Err(INVALID),
        }
        let mut result = json!({
            "next": scan.state.next_block(),
            "height": scan.height(),
            "pending": scan.pending(),
            "balance": balance
        });
        if op == 9 {
            result["address"] = json!(session.address);
            result["path"] = json!(PATH);
            result["node"] = json!(NODE);
        }
        Ok(Zeroizing::new(result.to_string().into_bytes()))
    })
}
