//! One password authorization per manual scan. Only encrypted checkpoints enter the profile.
use super::*;
use mnyawa_chains::monero::{self as xmr, Index, Keys, PRIMARY, Progress, State};
use sha3::{Digest, Sha3_256};
use std::sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicBool, Ordering},
    mpsc::{self, Receiver, TryRecvError},
};
use std::time::Instant;

const DAMAGED: &str = "Cannot read Monero checkpoint. Enter a restore height to rescan.";
const STOP: &str = "Monero scan stopped. Retry to resume.";
const DOMAIN: &[u8] = b"Mnyala Monero mainnet scan v1";

#[derive(Serialize, Deserialize)]
enum Derivation {
    CakeBip39,
}

#[derive(Default, Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScanStatus {
    #[default]
    Idle,
    Active,
    Paused,
    Failed(&'static str),
    Complete,
}

impl Account {
    pub fn monero_status(&self) -> ScanStatus {
        self.origin
            .as_ref()
            .and_then(|o| o.monero.as_ref())
            .map_or(ScanStatus::Idle, |cache| cache.status)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::watch) struct Cache {
    derivation: Derivation,
    index: Index,
    sealed: String,
    #[serde(skip)]
    status: ScanStatus,
}

pub(in crate::watch) fn valid(a: &Account) -> bool {
    a.origin.as_ref().is_some_and(|o| {
        o.path == xmr::PATH && o.monero.as_ref().is_some_and(|c| c.index == PRIMARY)
    }) && xmr::valid_primary(&a.address)
}

struct Encryption {
    cipher: XChaCha20Poly1305,
    address: String,
}
impl Encryption {
    fn new(entropy: &[u8], salt: [u8; 16], address: String) -> Self {
        let key = Zeroizing::new(<[u8; 32]>::from(
            Sha3_256::new()
                .chain_update(DOMAIN)
                .chain_update(salt)
                .chain_update(entropy)
                .finalize(),
        ));
        Self {
            cipher: XChaCha20Poly1305::new((&*key).into()),
            address,
        }
    }
    fn seal(&self, state: &State) -> Result<Cache> {
        let mut nonce = [0u8; 24];
        getrandom::fill(&mut nonce).map_err(|_| STORE)?;
        let bytes = Zeroizing::new(serde_json::to_vec(state).map_err(|_| STORE)?);
        let mut sealed = nonce.to_vec();
        sealed.extend(
            self.cipher
                .encrypt(
                    (&nonce).into(),
                    Payload {
                        msg: &bytes,
                        aad: self.address.as_bytes(),
                    },
                )
                .map_err(|_| STORE)?,
        );
        Ok(Cache {
            derivation: Derivation::CakeBip39,
            index: PRIMARY,
            sealed: hex::encode(sealed),
            status: ScanStatus::Idle,
        })
    }
    fn open(&self, cache: &Cache) -> Result<State> {
        let bytes = hex::decode(&cache.sealed).map_err(|_| DAMAGED)?;
        let (nonce, msg) = bytes.split_at_checked(24).ok_or(DAMAGED)?;
        let nonce: &[u8; 24] = nonce.try_into().map_err(|_| DAMAGED)?;
        let plain = Zeroizing::new(
            self.cipher
                .decrypt(
                    nonce.into(),
                    Payload {
                        msg,
                        aad: self.address.as_bytes(),
                    },
                )
                .map_err(|_| DAMAGED)?,
        );
        serde_json::from_slice(&plain).map_err(|_| DAMAGED)
    }
}

#[derive(Default)]
struct Pending {
    displayed: Option<(u64, u64)>,
    checkpoint: Option<Progress>,
    dirty: usize,
    completed: u64,
    saved: Option<u64>,
}

const CHECKPOINT: usize = 256;
impl Pending {
    fn record(&mut self, progress: Progress) {
        self.displayed = Some((progress.next - 1, progress.height - 1));
        self.dirty += 1;
        self.completed += 1;
        self.checkpoint = Some(progress);
    }
    fn due(&self) -> bool {
        self.dirty >= CHECKPOINT
            || self
                .checkpoint
                .as_ref()
                .is_some_and(|p| p.balance.is_some())
    }
}

#[derive(Default)]
pub struct Details {
    pub activity: xmr::Activity,
    pub saved: Option<u64>,
    pub unsaved: usize,
    pub elapsed: f64,
    pub speed: f64,
    pub blocks: Option<(u64, u64)>,
}

pub struct Job {
    monitor: xmr::Monitor,
    seed: SeedWallet,
    address: String,
    cancel: Arc<AtomicBool>,
    pending: Arc<Mutex<Pending>>,
    ready: Arc<Condvar>,
    state: Arc<Mutex<State>>,
    encryption: Encryption,
    started: Instant,
    errors: Receiver<&'static str>,
}
impl Drop for Job {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
        let _guard = self.pending.lock();
        self.ready.notify_one();
    }
}

pub struct Update {
    pub index: usize,
    pub done: bool,
}

impl Job {
    pub fn blocks(&self) -> Option<(u64, u64)> {
        self.pending.lock().ok()?.displayed
    }

    pub fn details(&self) -> Details {
        let slot = self.pending.lock().unwrap_or_else(|e| e.into_inner());
        let elapsed = self.started.elapsed().as_secs_f64().max(0.001);
        Details {
            activity: self.monitor.snapshot(),
            saved: slot.saved,
            unsaved: slot.dirty,
            elapsed,
            speed: slot.completed as f64 / elapsed,
            blocks: slot.displayed,
        }
    }

    pub fn index(&self, p: &Profile) -> Option<usize> {
        p.accounts().iter().position(|a| {
            a.network == "xmr"
                && a.address == self.address
                && a.origin.as_ref().is_some_and(|o| o.salt == self.seed.salt)
        })
    }

    fn prepare(&self, p: &mut Profile) -> Result<usize> {
        if let Some(index) = self.index(p) {
            return Ok(index);
        }
        // Persist the initial restore point before contacting the node.
        let index = p.data.accounts.len();
        p.data.accounts.push(Account {
            group: self.seed.group.clone(),
            wallet: self.seed.wallet.clone(),
            network: "xmr".into(),
            address: self.address.clone(),
            stake: Default::default(),
            tokens: vec![],
            tokens_collapsed: false,
            hyper_missing: 0,
            selected_network: false,
            origin: Some(Origin {
                salt: self.seed.salt,
                path: xmr::PATH.into(),
                monero: Some(
                    self.encryption
                        .seal(&*self.state.lock().map_err(|_| STOP)?)?,
                ),
            }),
            balance: None,
            price: None,
            previous: None,
            balance_status: LookupStatus::default(),
            price_status: LookupStatus::default(),
        });
        let previous = p.data.version;
        p.data.version = p.data.version.max(12);
        if let Err(e) = p.save() {
            p.data.version = previous;
            p.data.accounts.pop();
            return Err(e);
        }
        Ok(index)
    }

    fn status(&self, p: &mut Profile, status: ScanStatus) {
        if let Some(index) = self.index(p) {
            let account = &mut p.data.accounts[index];
            if let Some(cache) = account.origin.as_mut().and_then(|o| o.monero.as_mut()) {
                cache.status = status;
                account.balance_status = LookupStatus {
                    primary: match status {
                        ScanStatus::Complete => Some(true),
                        ScanStatus::Failed(_) => Some(false),
                        _ => None,
                    },
                    backup: None,
                };
            }
        }
    }

    pub fn pause(self, p: &mut Profile) -> Result<()> {
        self.cancel.store(true, Ordering::Release);
        match self.flush(p, true) {
            Ok(Some(update)) if update.done => {}
            Ok(_) => self.status(p, ScanStatus::Paused),
            Err(e) => {
                self.status(p, ScanStatus::Failed(e));
                return Err(e);
            }
        }
        Ok(())
    }

    fn flush(&self, p: &mut Profile, force: bool) -> Result<Option<Update>> {
        // Match the coordinator's lock order. No lock spans a network request.
        let state = self.state.lock().map_err(|_| STOP)?;
        let mut slot = self.pending.lock().map_err(|_| STOP)?;
        if !force && !slot.due() {
            return Ok(None);
        }
        let Some(progress) = slot.checkpoint.take() else {
            return Ok(None);
        };
        slot.dirty = 0;
        self.ready.notify_one();
        drop(slot);
        // A rewind can invalidate the last reported position before replay starts.
        if state.next_block() != progress.next {
            return Ok(None);
        }
        let cache = self.encryption.seal(&state)?;
        drop(state);
        let last = progress.next.checked_sub(1);
        let update = self.commit(p, cache, progress)?;
        self.pending.lock().map_err(|_| STOP)?.saved = last;
        Ok(Some(update))
    }

    pub fn poll(&self, p: &mut Profile) -> Result<Option<Update>> {
        let error = self.errors.try_recv();
        let result = self
            .flush(p, !matches!(error, Err(TryRecvError::Empty)))
            .and_then(|update| match error {
                Ok(e) => Err(e),
                Err(TryRecvError::Disconnected) if !update.as_ref().is_some_and(|u| u.done) => {
                    Err(STOP)
                }
                _ => Ok(update),
            });
        if let Err(e) = result {
            self.status(p, ScanStatus::Failed(e));
        }
        result
    }

    fn commit(&self, p: &mut Profile, cache: Cache, progress: Progress) -> Result<Update> {
        // A late update cannot recreate a deleted account.
        let index = self.index(p).ok_or(STOP)?;
        let a = &mut p.data.accounts[index];
        let old = a.origin.as_mut().ok_or(INVALID)?.monero.replace(cache);
        let snapshot = a.balance.clone();
        if let Some(amount) = progress.balance {
            a.balance = Some(Snapshot::new(amount.into()));
        }
        if let Err(e) = p.save() {
            let a = &mut p.data.accounts[index];
            a.origin.as_mut().ok_or(INVALID)?.monero = old;
            a.balance = snapshot;
            return Err(e);
        }
        self.status(
            p,
            if progress.balance.is_some() {
                ScanStatus::Complete
            } else {
                ScanStatus::Active
            },
        );
        Ok(Update {
            index,
            done: progress.balance.is_some(),
        })
    }
}

impl Profile {
    pub fn monero_index(&self, location: (&str, &str)) -> Option<usize> {
        self.accounts()
            .iter()
            .position(|a| a.network == "xmr" && a.location() == location)
    }
    pub fn start_monero(
        &mut self,
        location: (&str, &str),
        password: Zeroizing<String>,
        restore: Option<u64>,
    ) -> Result<(usize, Job)> {
        let seed = self
            .data
            .seeds
            .iter()
            .find(|s| s.location() == location)
            .ok_or(LOCKED)?
            .clone();
        let entropy = self.unlock(seed.salt, &password)?;
        drop(password);
        let keys = Keys::cake(&entropy)?;
        let address = keys.address();
        let encryption = Encryption::new(&entropy, seed.salt, address.clone());
        drop(entropy);
        let existing = self.monero_index(location).map(|i| &self.accounts()[i]);
        if existing.is_some_and(|a| a.address != address)
            || self
                .accounts()
                .iter()
                .any(|a| a.network == "xmr" && a.address == address && a.location() != location)
        {
            return Err("Monero address mismatch or already saved elsewhere.");
        }
        let state = match restore {
            Some(height) => State::new(height),
            None => encryption.open(
                existing
                    .and_then(|a| a.origin.as_ref()?.monero.as_ref())
                    .ok_or(DAMAGED)?,
            )?,
        };
        let (tx, errors) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let pending = Arc::new(Mutex::new(Pending {
            saved: state.last_scanned(),
            ..Pending::default()
        }));
        let monitor = xmr::Monitor::default();
        let state = Arc::new(Mutex::new(state));
        let ready = Arc::new(Condvar::new());
        let job = Job {
            monitor: monitor.clone(),
            started: Instant::now(),
            encryption,
            ready: ready.clone(),
            state: state.clone(),
            seed,
            address,
            cancel,
            pending: pending.clone(),
            errors,
        };
        let index = job.prepare(self)?;
        std::thread::Builder::new()
            .spawn(move || {
                let result = xmr::scan(
                    keys,
                    &state,
                    &monitor,
                    flag.clone(),
                    |current, latest| {
                        if let Ok(mut slot) = pending.lock() {
                            slot.displayed = Some((current, latest));
                            // Do not overwrite a full batch before the terminal takes it.
                            let _guard = ready.wait_while(slot, |slot| {
                                slot.due() && !flag.load(Ordering::Acquire)
                            });
                        }
                    },
                    |_, progress| {
                        let mut slot = pending.lock().map_err(|_| STOP)?;
                        slot.record(progress);
                        Ok(())
                    },
                );
                if let Err(e) = result {
                    let _ = tx.send(e);
                }
            })
            .map_err(|_| {
                job.status(self, ScanStatus::Failed(STOP));
                STOP
            })?;
        job.status(self, ScanStatus::Active);
        Ok((index, job))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monero_checkpoints_follow_verified_count_instead_of_block_height() {
        let mut slot = Pending::default();
        for completed in 1..=256 {
            slot.record(Progress {
                next: 123456 + completed,
                height: 200000,
                balance: None,
            });
            assert_eq!(slot.completed, completed);
            assert_eq!(slot.displayed, Some((123455 + completed, 199999)));
            assert_eq!(slot.due(), completed == 256);
        }
        let mut last = Pending::default();
        last.record(Progress {
            next: 123457,
            height: 123457,
            balance: Some(0),
        });
        assert!(last.due());
    }

    #[test]
    fn monero_migration_encryption_cached_balance_and_rollback() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let entropy = [7; 16];
        let password = Zeroizing::new("x".repeat(16));
        let vault = Sealed::new(&entropy, &password).unwrap();
        vault.install(dir.path()).unwrap();
        let seed = SeedWallet {
            group: MAIN.into(),
            wallet: "Seed".into(),
            salt: vault.salt,
        };
        p.data
            .wallets
            .insert((seed.group.clone(), seed.wallet.clone()));
        p.data.seeds.push(seed.clone());
        p.data.version = 11;
        p.save().unwrap();
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert!(
            p.start_monero(seed.location(), Zeroizing::default(), Some(0))
                .is_err()
        );
        let address = Keys::cake(&entropy).unwrap().address();
        let enc = Encryption::new(&entropy, seed.salt, address.clone());
        let job = Job {
            monitor: Default::default(),
            started: Instant::now(),
            ready: Arc::default(),
            state: Arc::new(Mutex::new(State::new(123456))),
            encryption: Encryption::new(&entropy, seed.salt, address.clone()),
            seed: seed.clone(),
            address,
            cancel: Arc::new(AtomicBool::new(false)),
            pending: Arc::default(),
            errors: mpsc::channel().1,
        };
        let state = State::new(123456);
        let update = |p: &mut Profile, balance| {
            job.commit(
                p,
                enc.seal(&state).unwrap(),
                Progress {
                    next: 123457,
                    height: 123457,
                    balance,
                },
            )
        };
        let path = p.path.clone();
        p.path = dir.path().join("missing/profile");
        assert!(job.prepare(&mut p).is_err());
        assert!(p.accounts().is_empty() && p.data.version == 11);
        p.path = path.clone();
        assert_eq!(job.prepare(&mut p), Ok(0));
        assert_eq!(job.index(&p), Some(0));
        assert!(p.accounts()[0].balance().is_none());
        let paused = Job {
            monitor: Default::default(),
            started: Instant::now(),
            ready: Arc::default(),
            state: Arc::new(Mutex::new(State::new(123456))),
            encryption: Encryption::new(&entropy, seed.salt, job.address.clone()),
            seed: seed.clone(),
            address: job.address.clone(),
            cancel: Arc::new(AtomicBool::new(false)),
            pending: Arc::default(),
            errors: mpsc::channel().1,
        };
        let cancelled = paused.cancel.clone();
        let mut partial = serde_json::to_value(&state).unwrap();
        partial["next"] = serde_json::json!(123457);
        partial["recent"] = serde_json::json!(vec![[1u8; 32]]);
        let partial: State = serde_json::from_value(partial).unwrap();
        *paused.state.lock().unwrap() = partial;
        paused.pending.lock().unwrap().record(Progress {
            next: 123457,
            height: 123500,
            balance: None,
        });
        assert!(paused.flush(&mut p, false).unwrap().is_none());
        paused.pause(&mut p).unwrap();
        assert!(cancelled.load(Ordering::Acquire));
        assert_eq!(p.accounts()[0].monero_status(), ScanStatus::Paused);
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        let saved = p.accounts()[0]
            .origin
            .as_ref()
            .unwrap()
            .monero
            .as_ref()
            .unwrap();
        assert_eq!(enc.open(saved).unwrap().next_block(), 123457);
        assert!(p.accounts()[0].balance().is_none());
        assert!(job.poll(&mut p).is_err());
        assert_eq!(p.accounts()[0].monero_status(), ScanStatus::Failed(STOP));
        assert_eq!(p.accounts()[0].balance_status.success(), Some(false));
        update(&mut p, None).unwrap();
        assert_eq!(p.accounts()[0].monero_status(), ScanStatus::Active);
        update(&mut p, Some(1_000_000_000_001)).unwrap();
        assert_eq!(p.accounts()[0].monero_status(), ScanStatus::Complete);
        let file = fs::read_to_string(&path).unwrap();
        assert!(
            file.contains("1000000000001")
                && file.contains("CakeBip39")
                && file.contains(&job.address)
        );
        assert!(
            !file.contains("restore") && !file.contains("outputs") && !file.contains("previous")
        );
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.data.version, 12);
        let a = &p.accounts()[0];
        assert_eq!(a.monero_status(), ScanStatus::Idle);
        assert_eq!(a.balance().unwrap().0, "1.000000000001");
        assert!(a.cached_balance() && a.candidate().is_none());
        assert!(matches!(a.target().scope, Scope::Prices { .. }));
        let cache = a.origin.as_ref().unwrap().monero.as_ref().unwrap();
        assert!(enc.open(cache).is_ok());
        assert!(
            Encryption::new(&entropy, [1; 16], job.address.clone())
                .open(cache)
                .is_err()
        );
        let sealed = cache.sealed.clone();
        p.path = dir.path().join("missing/profile");
        assert!(update(&mut p, Some(0)).is_err());
        let cache = p.data.accounts[0]
            .origin
            .as_mut()
            .unwrap()
            .monero
            .as_mut()
            .unwrap();
        assert_eq!(cache.sealed, sealed);
        cache.sealed.pop();
        assert!(p.start_monero(seed.location(), password, None).is_err());
        p.path = path;
        update(&mut p, None).unwrap();
        assert_eq!(p.accounts()[0].balance().unwrap().0, "1.000000000001");
        p.delete_account(0).unwrap();
        assert!(update(&mut p, Some(1)).is_err());
        assert!(p.accounts().is_empty() && p.has_vault());
    }
}
