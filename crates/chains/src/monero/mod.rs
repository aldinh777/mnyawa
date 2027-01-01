//! Mainnet balance scanning. The node receives only public block requests.
#[cfg(any(test, target_arch = "wasm32"))]
mod browser;
#[cfg(not(target_arch = "wasm32"))]
mod monitor;
mod wire;
#[cfg(any(test, target_arch = "wasm32"))]
pub use browser::BrowserScan;
#[cfg(not(target_arch = "wasm32"))]
mod node;
#[cfg(not(target_arch = "wasm32"))]
mod pipeline;
use bitcoin::{
    bip32::{DerivationPath, Xpriv},
    secp256k1::Secp256k1,
};
use curve25519_dalek::{EdwardsPoint, Scalar};
use monero_wallet::{
    Scanner, ViewPair,
    address::{AddressType, MoneroAddress, Network},
    ed25519::{Point, Scalar as MoneroScalar},
    extra::Extra,
    interface::ScannableBlock,
    io::VarInt,
    transaction::{Input, TransactionPrefix},
};
#[cfg(not(target_arch = "wasm32"))]
pub use monitor::{Activity, Download, Monitor, Transfer};
#[cfg(not(target_arch = "wasm32"))]
use pipeline::{Flow, parallel};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use zeroize::{Zeroize, Zeroizing};

#[cfg(not(target_arch = "wasm32"))]
const QUEUE_SIZE: usize = 4;
#[cfg(not(target_arch = "wasm32"))]
const MAX_WORKERS: usize = 16;

pub use crate::{MONERO_NODE as NODE, MONERO_PATH as PATH};
const BAD: &str = "Invalid Monero block data";
const KEY: &str = "Cannot derive Monero account";
type Result<T> = std::result::Result<T, &'static str>;
type Hash = [u8; 32];

pub fn valid_primary(address: &str) -> bool {
    MoneroAddress::from_str(Network::Mainnet, address)
        .is_ok_and(|a| matches!(a.kind(), AddressType::Legacy) && a.to_string() == address)
}

pub struct Keys {
    spend: Zeroizing<Scalar>,
    view: Zeroizing<Scalar>,
    pair: ViewPair,
}

impl Keys {
    pub fn cake(entropy: &[u8]) -> Result<Self> {
        let mnemonic = bip39::Mnemonic::from_entropy(entropy).map_err(|_| KEY)?;
        let seed = Zeroizing::new(mnemonic.to_seed(""));
        let mut root = Xpriv::new_master(bitcoin::Network::Bitcoin, &*seed).map_err(|_| KEY)?;
        let path = PATH.parse::<DerivationPath>().map_err(|_| KEY)?;
        let child = root.derive_priv(&Secp256k1::new(), &path);
        root.private_key.non_secure_erase();
        let mut child = child.map_err(|_| KEY)?;
        // Cake interprets the BIP32 bytes as little-endian without reversing them.
        let bytes = Zeroizing::new(child.private_key.secret_bytes());
        child.private_key.non_secure_erase();
        let spend = Zeroizing::new(Scalar::from_bytes_mod_order(*bytes));
        let view = Zeroizing::new(MoneroScalar::hash(spend.as_bytes()).into());
        Self::new(spend, view)
    }

    fn new(spend: Zeroizing<Scalar>, view: Zeroizing<Scalar>) -> Result<Self> {
        if *spend == Scalar::ZERO || *view == Scalar::ZERO {
            return Err(KEY);
        }
        let pair = ViewPair::new(
            Point::from(EdwardsPoint::mul_base(&spend)),
            Zeroizing::new(MoneroScalar::from(*view)),
        )
        .map_err(|_| KEY)?;
        Ok(Self { spend, view, pair })
    }
    pub fn address(&self) -> String {
        self.pair.legacy_address(Network::Mainnet).to_string()
    }

    fn image(&self, key: Point, offset: Scalar) -> Hash {
        let secret = Zeroizing::new(*self.spend + offset);
        (*secret * Point::biased_hash(key.compress().to_bytes()).into())
            .compress()
            .to_bytes()
    }
    // monero-wallet scans version 2 only. Version 1 carries explicit amounts.
    fn legacy(&self, tx: &TransactionPrefix, changes: &mut Changes) -> Result<()> {
        let Some((keys, additional)) = Extra::read(&mut tx.extra.as_slice())
            .ok()
            .and_then(|e| e.keys())
        else {
            return Ok(());
        };
        for (i, out) in tx.outputs.iter().enumerate() {
            let Some(point) = out.key.decompress() else {
                continue;
            };
            for public in keys
                .iter()
                .chain(additional.as_ref().and_then(|a| a.get(i)))
            {
                let mut data = Zeroizing::new(
                    (*self.view * (*public).into())
                        .mul_by_cofactor()
                        .compress()
                        .to_bytes()
                        .to_vec(),
                );
                VarInt::write(&i, &mut *data).map_err(|_| BAD)?;
                let offset = Zeroizing::new(MoneroScalar::hash(&*data).into());
                if EdwardsPoint::mul_base(&offset) + self.pair.spend().into() == point.into() {
                    changes
                        .receipts
                        .push((self.image(point, *offset), out.amount.ok_or(BAD)?));
                    break;
                }
            }
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Index {
    pub account: u32,
    pub subaddress: u32,
}
pub const PRIMARY: Index = Index {
    account: 0,
    subaddress: 0,
};

#[derive(Serialize, Deserialize)]
struct Owned {
    index: Index,
    amount: u64,
    received: u64,
    spent: Option<u64>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    coverage: Vec<Index>,
    restore: u64,
    next: u64,
    recent: VecDeque<Hash>,
    // Retain spent images so repeated output keys cannot inflate the balance.
    outputs: BTreeMap<String, Owned>,
}
impl Drop for State {
    fn drop(&mut self) {
        for (mut image, mut out) in std::mem::take(&mut self.outputs) {
            image.zeroize();
            out.amount.zeroize();
        }
    }
}
impl State {
    pub fn new(restore: u64) -> Self {
        Self {
            coverage: vec![PRIMARY],
            restore,
            next: restore,
            recent: VecDeque::new(),
            outputs: BTreeMap::new(),
        }
    }
    fn receive(&mut self, image: Hash, amount: u64) {
        self.outputs.entry(hex::encode(image)).or_insert(Owned {
            index: PRIMARY,
            amount,
            received: self.next,
            spent: None,
        });
    }
    fn spend(&mut self, image: Hash) {
        if let Some(out) = self.outputs.get_mut(&hex::encode(image)) {
            out.spent.get_or_insert(self.next);
        }
    }
    fn balance(&self) -> Result<u64> {
        self.outputs
            .values()
            .filter(|o| o.spent.is_none())
            .try_fold(0u64, |n, o| n.checked_add(o.amount).ok_or(BAD))
    }

    pub fn last_scanned(&self) -> Option<u64> {
        self.previous().and_then(|_| self.next.checked_sub(1))
    }

    pub fn next_block(&self) -> u64 {
        self.next
    }

    // Heights count blocks, while block numbers start at zero.
    #[cfg(not(target_arch = "wasm32"))]
    fn current(&self) -> u64 {
        self.next.saturating_sub(1).max(self.restore)
    }

    fn previous(&self) -> Option<Hash> {
        self.recent.back().copied()
    }

    // Keep an anchor before the last 64 blocks. Never silently restart a long scan.
    fn rewind(&mut self) -> Result<()> {
        let keep = usize::from(self.next - self.restore > self.recent.len() as u64);
        if self.recent.len() <= keep {
            return Err("Deep Monero reorganization. Enter a restore height.");
        }
        self.next -= (self.recent.len() - keep) as u64;
        self.recent.truncate(keep);
        self.outputs.retain(|_, out| {
            if out.spent.is_some_and(|h| h >= self.next) {
                out.spent = None
            }
            out.received < self.next
        });
        Ok(())
    }

    #[cfg(any(test, target_arch = "wasm32"))]
    fn apply(&mut self, keys: &Keys, scanner: &mut Scanner, block: ScannableBlock) -> Result<()> {
        self.merge(inspect(keys, scanner, block)?)
    }

    fn merge(&mut self, changes: Changes) -> Result<()> {
        if changes.number != self.next || self.previous().is_some_and(|h| h != changes.previous) {
            return Err(BAD);
        }
        for &(image, amount) in changes.receipts.iter() {
            self.receive(image, amount);
        }
        for &image in &changes.spends {
            self.spend(image);
        }
        if self.recent.len() == 65 {
            self.recent.pop_front();
        }
        self.recent.push_back(changes.hash);
        self.next += 1;
        Ok(())
    }
}

struct Changes {
    number: u64,
    previous: Hash,
    hash: Hash,
    receipts: Zeroizing<Vec<(Hash, u64)>>,
    spends: Vec<Hash>,
}

fn inspect(keys: &Keys, scanner: &mut Scanner, block: ScannableBlock) -> Result<Changes> {
    let mut changes = Changes {
        number: block.block.number() as u64,
        previous: block.block.header.previous,
        hash: block.block.hash(),
        receipts: Zeroizing::default(),
        spends: vec![],
    };
    let miner = block.block.miner_transaction();
    if miner.version() == 1 {
        keys.legacy(miner.prefix(), &mut changes)?
    }
    for tx in &block.transactions {
        if tx.version() == 1 {
            keys.legacy(tx.prefix(), &mut changes)?
        }
        for input in &tx.prefix().inputs {
            let Input::ToKey { key_image, .. } = input else {
                return Err(BAD);
            };
            changes.spends.push(key_image.to_bytes());
        }
    }
    for output in scanner
        .scan(block)
        .map_err(|_| BAD)?
        .ignore_additional_timelock()
    {
        changes.receipts.push((
            keys.image(output.key(), output.key_offset().into()),
            output.commitment().amount,
        ));
    }

    Ok(changes)
}

#[cfg(not(target_arch = "wasm32"))]
pub struct Progress {
    pub next: u64,
    pub height: u64,
    pub balance: Option<u64>,
}

#[cfg(not(target_arch = "wasm32"))]
pub fn scan(
    keys: Keys,
    state: &Mutex<State>,
    monitor: &Monitor,
    cancel: Arc<AtomicBool>,
    report: impl Fn(u64, u64),
    save: impl FnMut(&State, Progress) -> Result<()>,
) -> Result<()> {
    let mut node = node::Node::new()?;
    run(
        keys,
        state,
        (node.height, node.initial_tip, monitor),
        cancel,
        report,
        save,
        |first, count| node.fetch(first, count, monitor),
    )
}

#[cfg(not(target_arch = "wasm32"))]
fn run(
    keys: Keys,
    shared: &Mutex<State>,
    (height, tip, monitor): (u64, Hash, &Monitor),
    cancel: Arc<AtomicBool>,
    report: impl Fn(u64, u64),
    mut save: impl FnMut(&State, Progress) -> Result<()>,
    mut fetch: impl FnMut(u64, u64) -> Result<node::Batch> + Send,
) -> Result<()> {
    let lock = || shared.lock().map_err(|_| BAD);
    let mut state = lock()?;
    if state.coverage != [PRIMARY] {
        return Err("Monero coverage changed. Rescan from restore height.");
    }
    if height == 0 || state.next > height {
        return Err(BAD);
    }
    if state.next == height && state.previous().is_some() {
        if state.previous() == Some(tip) {
            return save(
                &state,
                Progress {
                    next: height,
                    height,
                    balance: Some(state.balance()?),
                },
            );
        }
        state.rewind()?;
    }
    monitor.update(|a| {
        a.next = state.next;
        a.height = height;
    });
    let current = state.current();
    drop(state);
    report(current, height - 1);
    let mut height = height;
    while !cancel.load(Ordering::Acquire) {
        let start = lock()?.next;
        if start == height {
            return Err("Scan height exceeds the node tip. Check height or retry.");
        }
        let outcome = parallel(
            &keys,
            (start, height),
            monitor,
            &cancel,
            &mut fetch,
            |changes, tip, first| {
                let mut state = lock()?;
                if cancel.load(Ordering::Acquire) {
                    return Ok(Flow::Stop);
                }
                height = tip;
                // The first new block authenticates the saved anchor without downloading it again.
                if first
                    && state
                        .previous()
                        .is_some_and(|hash| hash != changes.previous)
                {
                    state.rewind()?;
                    monitor.update(|a| {
                        a.next = state.next;
                        a.height = height;
                    });
                    let current = state.current();
                    drop(state);
                    report(current, height - 1);
                    return Ok(Flow::Rewind);
                }
                state.merge(changes)?;
                monitor.update(|a| {
                    a.merging -= 1;
                    a.next = state.next;
                    a.height = height;
                });
                let done = state.next == height;
                save(
                    &state,
                    Progress {
                        next: state.next,
                        height,
                        balance: done.then(|| state.balance()).transpose()?,
                    },
                )?;
                let current = state.current();
                drop(state);
                report(current, height - 1);
                Ok(Flow::Continue)
            },
        )?;
        if !matches!(outcome, Flow::Rewind) {
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
