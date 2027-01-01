//! Versioned local vault. Only public derivation references enter watch.json.
pub mod monero;
use super::*;
use crate::seal::{self, SIZE};
use chacha20poly1305::{
    KeyInit, XChaCha20Poly1305,
    aead::{Aead, Payload},
};
use mnyawa_chains::near::{self, Names};
use mnyawa_chains::recovery::{self, Candidate, Proof};
use std::io::{Read, Write};
use zeroize::Zeroizing;

const LOCKED: &str = "Cannot unlock. Check password and vault file.";
const STORE: &str = "Cannot create encrypted vault";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Origin {
    salt: [u8; 16],
    pub(super) path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) monero: Option<monero::Cache>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SeedWallet {
    pub(super) group: String,
    pub(super) wallet: String,
    salt: [u8; 16],
}
impl SeedWallet {
    pub(super) fn location(&self) -> (&str, &str) {
        (&self.group, &self.wallet)
    }
}

pub(super) fn validate_sources(data: &mut Data) -> Result<()> {
    let mut keys = BTreeMap::new();
    for seed in &data.seeds {
        let location = (seed.group.clone(), seed.wallet.clone());
        if !valid_name(&seed.group)
            || !valid_name(&seed.wallet)
            || !(data.wallets.contains(&location)
                || data
                    .accounts
                    .iter()
                    .any(|a| a.location() == seed.location()))
            || keys.insert(location, seed.salt).is_some()
        {
            return Err(INVALID);
        }
    }
    for a in &data.accounts {
        if let Some(origin) = &a.origin {
            let location = (a.group.clone(), a.wallet.clone());
            if data.version < 6 {
                if keys
                    .insert(location, origin.salt)
                    .is_some_and(|s| s != origin.salt)
                {
                    return Err(INVALID);
                }
            } else if keys.get(&location) != Some(&origin.salt) {
                return Err(INVALID);
            }
        }
    }
    if !keys.is_empty() && data.version < 6 {
        data.seeds = keys
            .into_iter()
            .map(|((group, wallet), salt)| SeedWallet {
                group,
                wallet,
                salt,
            })
            .collect();
        data.version = 6;
    }
    Ok(())
}

pub struct Derived {
    candidate: Candidate,
    seed: SeedWallet,
}

impl Derived {
    pub fn candidate(&self) -> &Candidate {
        &self.candidate
    }
}

fn filename(dir: &Path, salt: [u8; 16]) -> PathBuf {
    dir.join(format!("vault-v1-{:032x}.bin", u128::from_be_bytes(salt)))
}

struct Sealed {
    salt: [u8; 16],
    encrypted: Vec<u8>,
}

impl Sealed {
    fn new(entropy: &[u8], password: &str) -> Result<Self> {
        let mut salt = [0; 16];
        let mut nonce = [0; 24];
        getrandom::fill(&mut salt).map_err(|_| STORE)?;
        getrandom::fill(&mut nonce).map_err(|_| STORE)?;
        let encrypted = seal::encrypt(entropy, password, salt, nonce)?;
        Ok(Self { salt, encrypted })
    }

    fn install(&self, dir: &Path) -> Result<PathBuf> {
        let path = filename(dir, self.salt);
        let mut tmp = tempfile::NamedTempFile::new_in(dir).map_err(|_| STORE)?;
        tmp.write_all(&self.encrypted)
            .and_then(|()| tmp.as_file().sync_all())
            .map_err(|_| STORE)?;
        tmp.persist_noclobber(&path).map_err(|_| STORE)?;
        Ok(path)
    }
}

/// An unsaved 12-word wallet. Creation writes nothing until backup verification.
pub struct NewSeed {
    phrase: bip39::Mnemonic,
    positions: [usize; 3],
    sealed: Sealed,
    anchor: Option<[u8; 16]>,
}

impl NewSeed {
    pub fn phrase(&self) -> &bip39::Mnemonic {
        &self.phrase
    }

    /// One-based positions in the order the user must enter them.
    pub fn positions(&self) -> [usize; 3] {
        self.positions
    }
}

pub struct Import {
    sealed: Sealed,
    anchor: Option<[u8; 16]>,
    candidates: Vec<Candidate>,
    funded: Vec<(usize, Snapshot, LookupStatus)>,
    failed: Vec<usize>,
    completed: Vec<bool>,
    started: BTreeSet<&'static str>,
    pub names_incomplete: bool,
}

impl Profile {
    fn anchor(&self) -> Option<[u8; 16]> {
        self.data.seeds.first().map(|seed| seed.salt)
    }

    pub fn has_vault(&self) -> bool {
        self.anchor().is_some()
    }

    fn authenticate_vault(&self, password: &str) -> Result<Option<[u8; 16]>> {
        let anchor = self.anchor();
        if let Some(salt) = anchor {
            // Authenticate locally before preparing another vault. Drop the
            // decrypted buffer immediately. Only the public salt binds the review.
            drop(self.unlock(salt, password)?);
        }
        Ok(anchor)
    }

    pub fn prepare_seed(&self, password: &str) -> Result<NewSeed> {
        let anchor = self.authenticate_vault(password)?;
        let mut entropy = Zeroizing::new([0; 16]);
        getrandom::fill(&mut *entropy).map_err(|_| STORE)?;
        let phrase = bip39::Mnemonic::from_entropy(&*entropy).map_err(|_| STORE)?;
        let mut positions = [0; 3];
        for i in 0..positions.len() {
            loop {
                let mut draw = [0];
                getrandom::fill(&mut draw).map_err(|_| STORE)?;
                // Reject the incomplete range so each word is equally likely.
                let position = usize::from(draw[0] % 12) + 1;
                if draw[0] < 252 && !positions[..i].contains(&position) {
                    positions[i] = position;
                    break;
                }
            }
        }
        Ok(NewSeed {
            phrase,
            positions,
            sealed: Sealed::new(&*entropy, password)?,
            anchor,
        })
    }

    pub fn save_new_seed(
        &mut self,
        seed: &NewSeed,
        group: &str,
        wallet: &str,
        answers: &str,
    ) -> Result<()> {
        if self.anchor() != seed.anchor {
            return Err("Vault changed. Restart creation.");
        }
        let expected = seed
            .positions
            .map(|i| seed.phrase.words().nth(i - 1).unwrap());
        if !answers.split_ascii_whitespace().eq(expected) {
            return Err("Backup did not match. Check the three words in order.");
        }
        self.check_new_wallet(group, wallet)?;
        self.install_seed(&seed.sealed, group, wallet, vec![])
    }

    pub fn prepare_import(&self, entropy: &[u8], password: &str) -> Result<Import> {
        let anchor = self.authenticate_vault(password)?;
        let candidates = recovery::candidates(entropy)?;
        let sealed = Sealed::new(entropy, password)?;
        Ok(Import {
            anchor,
            sealed,
            completed: vec![false; candidates.len()],
            started: BTreeSet::new(),
            names_incomplete: false,
            candidates,
            funded: vec![],
            failed: vec![],
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanState {
    Queued,
    Fetching,
    Funded,
    Empty,
    Failed,
    Partial,
}

pub struct NetworkProgress {
    pub network: &'static Network,
    pub state: ScanState,
    pub done: usize,
    pub total: usize,
}

impl Import {
    pub fn progress(&self) -> Vec<NetworkProgress> {
        use ScanState::*;
        // Names arrive after the original targets. Keep them in NEAR's cell.
        let mut rows = Vec::<NetworkProgress>::new();
        for (i, c) in self.candidates.iter().enumerate() {
            let row = match rows.iter_mut().find(|r| r.network.slug == c.network.slug) {
                Some(row) => row,
                None => {
                    rows.push(NetworkProgress {
                        network: c.network,
                        state: Queued,
                        done: 0,
                        total: 0,
                    });
                    rows.last_mut().unwrap()
                }
            };
            row.total += 1;
            row.done += usize::from(self.completed[i]);
        }
        for row in &mut rows {
            let slug = row.network.slug;
            let belongs = |i: usize| self.candidates[i].network.slug == slug;
            let funded = self.funded.iter().any(|&(i, _, _)| belongs(i));
            let failed = self.failed.iter().copied().any(belongs)
                || (slug == "near" && self.names_incomplete);
            row.state = match (row.done == row.total, funded, failed) {
                (false, _, _) if self.started.contains(slug) || row.done > 0 => Fetching,
                (false, _, _) => Queued,
                (true, true, true) => Partial,
                (true, false, true) => Failed,
                (true, true, false) => Funded,
                (true, false, false) => Empty,
            };
        }
        rows
    }
    pub fn targets(&self) -> &[Candidate] {
        &self.candidates
    }
    pub fn funded(&self) -> usize {
        self.funded.len()
    }
    pub fn failures(&self) -> impl Iterator<Item = &Candidate> {
        self.failed.iter().map(|&i| &self.candidates[i])
    }
    fn record_names(&mut self, i: usize, names: Names) {
        let c = &self.candidates[i];
        if c.network.slug != "near" {
            return;
        }
        let network = c.network;
        let path = c.path.clone();
        self.names_incomplete = names.incomplete;
        for (address, balance) in names.balances {
            let index = self.candidates.len();
            self.candidates.push(Candidate {
                network,
                address,
                path: path.clone(),
            });
            self.completed.push(false);
            self.record(index, balance);
        }
    }
    fn record(&mut self, i: usize, lookup: Lookup<AtomicAmount>) {
        let Some(done) = self.completed.get_mut(i) else {
            return;
        };
        if std::mem::replace(done, true) {
            return;
        }
        let mut status = LookupStatus::default();
        match status.record(lookup) {
            Ok(AtomicAmount(0)) => {}
            Ok(v) => self.funded.push((i, Snapshot::new(v.0), status)),
            Err(_) => self.failed.push(i),
        }
    }
}

impl Account {
    pub fn candidate(&self) -> Option<Candidate> {
        if self.network == "xmr" {
            return None;
        }
        Some(Candidate {
            network: self.chain(),
            address: self.address.clone(),
            path: self.origin.as_ref()?.path.clone(),
        })
    }
}

impl Profile {
    /// Save only the encrypted wallet, without requiring or retaining discovery results.
    pub fn save_empty_import(&mut self, import: &Import, group: &str, wallet: &str) -> Result<()> {
        if self.anchor() != import.anchor {
            return Err("Vault changed. Restart the import.");
        }
        self.check_new_wallet(group, wallet)?;
        self.install_seed(&import.sealed, group, wallet, vec![])
    }

    pub fn save_funded(&mut self, import: &Import, group: &str, wallet: &str) -> Result<usize> {
        if self.anchor() != import.anchor {
            return Err("Vault changed. Restart the import.");
        }
        if import.completed.contains(&false) {
            return Err("Invalid or incomplete import");
        }
        self.check_new_wallet(group, wallet)?;
        let start = self.accounts().len();
        let mut funded = import.funded.iter().collect::<Vec<_>>();
        funded.sort_by_key(|v| v.0);
        let mut accounts = Vec::new();
        for &(i, ref snapshot, status) in funded {
            let c = &import.candidates[i];
            if self
                .accounts()
                .iter()
                .any(|a| a.tracks_address(c.network, &c.address))
            {
                continue;
            }
            accounts.push(Account {
                group: group.into(),
                wallet: wallet.into(),
                stake: Default::default(),
                tokens: vec![],
                tokens_collapsed: false,
                hyper_missing: 0,
                selected_network: false,
                network: c.network.slug.into(),
                address: c.address.clone(),
                origin: (c.network.slug != "near" || near::implicit(&c.address)).then(|| Origin {
                    salt: import.sealed.salt,
                    path: c.path.clone(),
                    monero: None,
                }),
                balance: Some(Snapshot {
                    time: snapshot.time,
                    value: snapshot.value.clone(),
                }),
                balance_status: status,
                price: None,
                previous: None,
                price_status: LookupStatus::default(),
            });
        }
        if accounts.is_empty() {
            return Err("No new funded addresses. Nothing saved.");
        }
        self.install_seed(&import.sealed, group, wallet, accounts)?;
        Ok(start)
    }

    fn check_new_wallet(&self, group: &str, wallet: &str) -> Result<()> {
        if !valid_name(group) || !valid_name(wallet) {
            return Err("Invalid group or wallet name");
        }
        if self
            .wallets()
            .iter()
            .any(|w| w.group == group && w.name == wallet)
        {
            return Err("Wallet already exists in this group.");
        }
        Ok(())
    }

    fn install_seed(
        &mut self,
        sealed: &Sealed,
        group: &str,
        wallet: &str,
        accounts: Vec<Account>,
    ) -> Result<()> {
        let dir = self.path.parent().ok_or(STORE)?;
        let path = sealed.install(dir)?;
        let previous = self.data.version;
        let start = self.accounts().len();
        let empty = accounts.is_empty();
        if empty {
            self.data.wallets.insert((group.into(), wallet.into()));
        }
        self.data.version = previous.max(if empty { 6 } else { 7 });
        self.data.seeds.push(SeedWallet {
            group: group.into(),
            wallet: wallet.into(),
            salt: sealed.salt,
        });
        self.data.accounts.extend(accounts);
        if let Err(e) = self.save() {
            if empty {
                self.data.wallets.remove(&(group.into(), wallet.into()));
            }
            self.data.accounts.truncate(start);
            self.data.version = previous;
            self.data.seeds.pop();
            fs::remove_file(path).map_err(|_| "Save failed. Encrypted vault remains on disk.")?;
            return Err(e);
        }
        Ok(())
    }

    pub fn is_seed_wallet(&self, location: (&str, &str)) -> bool {
        self.data.seeds.iter().any(|s| s.location() == location)
    }

    pub fn export_seed(&self, location: (&str, &str), password: &str) -> Result<bip39::Mnemonic> {
        let seed = self
            .data
            .seeds
            .iter()
            .find(|s| s.location() == location)
            .ok_or(LOCKED)?;
        let entropy = self.unlock(seed.salt, password)?;
        bip39::Mnemonic::from_entropy(&entropy).map_err(|_| LOCKED)
    }

    pub fn derive_next(
        &self,
        location: (&str, &str),
        n: &'static Network,
        contract: Option<recovery::Contract>,
        password: &str,
    ) -> Result<Derived> {
        let seed = self
            .data
            .seeds
            .iter()
            .find(|s| s.location() == location)
            .ok_or(LOCKED)?;
        let entropy = self.unlock(seed.salt, password)?;
        let saved: Vec<_> = self
            .accounts()
            .iter()
            .filter(|a| a.network == n.slug)
            .map(Account::address)
            .collect();
        let candidate = recovery::next_receiving(&entropy, n, &saved, contract)?;
        Ok(Derived {
            seed: seed.clone(),
            candidate,
        })
    }

    pub fn save_derived(&mut self, derived: &Derived) -> Result<usize> {
        let seed = &derived.seed;
        if !self
            .data
            .seeds
            .iter()
            .any(|s| s.location() == seed.location() && s.salt == seed.salt)
        {
            return Err(LOCKED);
        }
        let c = derived.candidate();
        self.insert_account(
            c.network,
            c.address.clone(),
            &seed.group,
            &seed.wallet,
            Some(Origin {
                salt: seed.salt,
                path: c.path.clone(),
                monero: None,
            }),
        )
    }

    pub fn prove(&self, index: usize, password: &str, challenge: &str) -> Result<Proof> {
        let account = self.accounts().get(index).ok_or(LOCKED)?;
        let origin = account.origin.as_ref().ok_or(LOCKED)?;
        let entropy = self.unlock(origin.salt, password)?;
        account
            .candidate()
            .ok_or(LOCKED)?
            .prove(&entropy, challenge)
    }

    fn unlock(&self, salt: [u8; 16], password: &str) -> Result<Zeroizing<Vec<u8>>> {
        let path = filename(self.path.parent().ok_or(LOCKED)?, salt);
        let mut bytes = Vec::new();
        File::open(path)
            .and_then(|f| f.take((SIZE + 1) as u64).read_to_end(&mut bytes))
            .map_err(|_| LOCKED)?;
        seal::decrypt(&bytes, password, salt)
    }
}

use std::{
    sync::{
        Arc, OnceLock,
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc,
    },
    thread,
};

const WORKERS: usize = 4;

enum ScanEvent {
    Started(&'static str),
    Finished(usize, Lookup<AtomicAmount>, Names),
}

pub struct Scan {
    replies: mpsc::Receiver<ScanEvent>,
    cancelled: Arc<AtomicBool>,
    next: Arc<AtomicUsize>,
    total: usize,
    done: usize,
}

impl Drop for Scan {
    fn drop(&mut self) {
        // Stop assigning addresses. In-flight lookups may still finish.
        self.cancelled.store(true, Ordering::Relaxed);
        self.next.store(self.total, Ordering::Relaxed);
    }
}

impl Scan {
    pub fn start(targets: &[Candidate]) -> Result<Self> {
        let client = OnceLock::new();
        Self::with_lookup(targets, move |_, c, cancelled| {
            let Ok(client) = client.get_or_init(Client::new) else {
                return (
                    Lookup {
                        result: Err("Cannot initialize HTTPS"),
                        used_backup: false,
                    },
                    Names {
                        incomplete: true,
                        ..Default::default()
                    },
                );
            };
            let balance = client.balance_lookup(c.network, &c.address);
            let names = if c.network.slug == "near" {
                client
                    .near_names(c.network, &c.address, || cancelled.load(Ordering::Relaxed))
                    .unwrap_or_else(|_| Names {
                        incomplete: true,
                        ..Default::default()
                    })
            } else {
                Names::default()
            };
            (balance, names)
        })
    }

    fn with_lookup(
        targets: &[Candidate],
        lookup: impl Fn(usize, &Candidate, &AtomicBool) -> (Lookup<AtomicAmount>, Names)
        + Send
        + Sync
        + 'static,
    ) -> Result<Self> {
        // Candidates are contiguous by network. Only one worker visits each
        // network so Bitcoin paths cannot burst against a single provider.
        let batches = Arc::new(
            targets
                .chunk_by(|a, b| a.network.slug == b.network.slug)
                .scan(0, |offset, batch| {
                    let start = *offset;
                    *offset += batch.len();
                    Some((start, batch.to_vec()))
                })
                .collect::<Vec<_>>(),
        );
        let lookup = Arc::new(lookup);
        let (send, replies) = mpsc::channel();
        let scan = Self {
            replies,
            cancelled: Arc::new(AtomicBool::new(false)),
            next: Arc::new(AtomicUsize::new(0)),
            total: targets.len(),
            done: 0,
        };
        for _ in 0..WORKERS.min(batches.len()) {
            let next = scan.next.clone();
            let cancelled = scan.cancelled.clone();
            let batches = batches.clone();
            let lookup = lookup.clone();
            let send = send.clone();
            thread::Builder::new()
                .spawn(move || {
                    loop {
                        let batch = next.fetch_add(1, Ordering::Relaxed);
                        let Some((start, targets)) = batches.get(batch) else {
                            break;
                        };
                        if send
                            .send(ScanEvent::Started(targets[0].network.slug))
                            .is_err()
                        {
                            return;
                        }
                        for (offset, target) in targets.iter().enumerate() {
                            if cancelled.load(Ordering::Relaxed) {
                                return;
                            }
                            let i = start + offset;
                            let (balance, names) = lookup(i, target, &cancelled);
                            if send.send(ScanEvent::Finished(i, balance, names)).is_err() {
                                return;
                            }
                        }
                    }
                })
                .map_err(|_| "Cannot start scan worker")?;
        }
        Ok(scan)
    }

    pub fn poll(&mut self, import: &mut Import) -> usize {
        while self.done < self.total {
            match self.replies.try_recv() {
                Ok(ScanEvent::Started(slug)) => {
                    import.started.insert(slug);
                }
                Ok(ScanEvent::Finished(i, lookup, names)) => {
                    import.record(i, lookup);
                    import.record_names(i, names);
                    self.done += 1;
                }
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    for i in 0..self.total {
                        import.record(
                            i,
                            Lookup {
                                result: Err("Lookup failed"),
                                used_backup: false,
                            },
                        );
                    }
                    self.done = self.total;
                }
            }
        }
        self.done + import.targets().len().saturating_sub(self.total)
    }
}

impl Import {
    pub fn results(&self) -> impl Iterator<Item = (&Candidate, String)> {
        self.failures()
            .map(|c| (c, "Unknown · lookup failed".into()))
            .chain(self.funded.iter().map(|(i, s, _)| {
                let c = &self.candidates[*i];
                (c, format!("Funded · {} atomic units", s.value))
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn new_seed_checks_backup_rolls_back_and_reopens_without_accounts() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let password = Zeroizing::new("x".repeat(18));
        let seed = p.prepare_seed(&password).unwrap();
        let location = ("Main", "Fresh");
        let file = filename(dir.path(), seed.sealed.salt);
        assert_eq!(seed.phrase().word_count(), 12);
        assert_eq!(
            seed.positions().into_iter().collect::<BTreeSet<_>>().len(),
            3
        );
        assert!(seed.positions().iter().all(|i| (1..=12).contains(i)));
        let mut answers = Zeroizing::new(String::with_capacity(32));
        for i in seed.positions() {
            answers.push_str(seed.phrase().words().nth(i - 1).unwrap());
            answers.push(' ');
        }
        assert!(p.save_new_seed(&seed, location.0, location.1, "").is_err());
        assert!(!file.exists());
        let profile = dir.path().join("watch.json");
        fs::create_dir(&profile).unwrap();
        assert!(
            p.save_new_seed(&seed, location.0, location.1, &answers)
                .is_err()
        );
        assert!(!file.exists() && !p.has_vault() && p.wallets().is_empty());
        fs::remove_dir(&profile).unwrap();
        p.save_new_seed(&seed, location.0, location.1, &answers)
            .unwrap();
        assert!(file.is_file());
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert!(p.accounts().is_empty() && p.is_seed_wallet(location));
        assert!(
            p.export_seed(location, &password)
                .unwrap()
                .eq(seed.phrase())
        );
        assert!(p.prepare_seed("wrong").is_err());
        let next = p.prepare_seed(&password).unwrap();
        assert!(next.phrase() != seed.phrase());
        assert!(p.save_new_seed(&seed, "Other", "Stale", &answers).is_err());
        let eth = mnyawa_chains::NETWORKS
            .iter()
            .find(|n| n.slug == "eth")
            .unwrap();
        let entry = p.derive_next(location, eth, None, &password).unwrap();
        assert_eq!(p.save_derived(&entry).unwrap(), 0);
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.accounts().len(), 1);
        assert!(p.is_seed_wallet(location));
    }

    #[test]
    fn funded_contracts_and_manual_selection_survive_reopen() {
        use recovery::Contract::*;
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let password = Zeroizing::new("x".repeat(16));
        let mut import = p.prepare_import(&[0; 16], &password).unwrap();
        for i in 0..import.targets().len() {
            let funded = matches!(
                import.targets()[i].contract(),
                Some(V4R1 | OpenZeppelin | Argent | Braavos)
            );
            import.record(
                i,
                Lookup {
                    result: Ok(AtomicAmount(u128::from(funded))),
                    used_backup: false,
                },
            );
        }
        assert_eq!(import.funded(), 4);
        p.save_funded(&import, MAIN, "Contracts").unwrap();
        let ton = import
            .targets()
            .iter()
            .find(|c| c.contract() == Some(W5))
            .unwrap();
        let derived = p
            .derive_next((MAIN, "Contracts"), ton.network, Some(W5), &password)
            .unwrap();
        assert_eq!(derived.candidate().address, ton.address);
        p.save_derived(&derived).unwrap();
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.accounts().len(), 5);
        for account in p.accounts() {
            let c = account.candidate().unwrap();
            assert!(c.contract().is_some());
            assert!(
                import
                    .targets()
                    .iter()
                    .any(|x| x.address == c.address && x.path == c.path)
            );
        }
    }

    #[test]
    fn bounded_scan_advances_without_polling_and_stops_on_cancel() {
        use std::time::Duration;
        let timeout = Duration::from_secs(3);
        let dir = tempfile::tempdir().unwrap();
        let p = Profile::open(dir.path()).unwrap();
        let mut import = p.prepare_import(&[0; 16], &"x".repeat(16)).unwrap();
        assert!(
            import
                .progress()
                .iter()
                .all(|row| row.state == ScanState::Queued)
        );
        let (started, events) = mpsc::channel();
        let mut scan = Scan::with_lookup(import.targets(), move |i, _, _| {
            let (resume, wait) = mpsc::channel();
            started.send((i, resume)).unwrap();
            wait.recv_timeout(timeout).unwrap();
            (
                Lookup {
                    result: Ok(AtomicAmount(0)),
                    used_backup: false,
                },
                Names::default(),
            )
        })
        .unwrap();
        let mut running = Vec::new();
        for _ in 0..WORKERS {
            running.push(events.recv_timeout(timeout).unwrap());
        }
        assert!(matches!(events.try_recv(), Err(mpsc::TryRecvError::Empty)));
        let active = running
            .iter()
            .map(|(i, _)| import.targets()[*i].network.slug)
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(active.len(), WORKERS);
        assert_eq!(scan.poll(&mut import), 0);
        let progress = import.progress();
        assert_eq!(progress.len(), 30);
        assert_eq!(
            progress
                .iter()
                .filter(|r| r.state == ScanState::Fetching)
                .count(),
            WORKERS
        );
        let btc = running.iter().position(|(i, _)| *i == 0).unwrap();
        running.remove(btc).1.send(()).unwrap();
        let next = events.recv_timeout(timeout).unwrap();
        assert_eq!(next.0, 1);
        running.push(next);
        assert_eq!(scan.poll(&mut import), 1);
        let progress = import.progress();
        assert_eq!(progress[0].state, ScanState::Fetching);
        assert_eq!((progress[0].done, progress[0].total), (1, 8));
        drop(scan);
        for (_, resume) in running {
            resume.send(()).unwrap()
        }
        assert!(matches!(
            events.recv_timeout(timeout),
            Err(mpsc::RecvTimeoutError::Disconnected)
        ));
    }

    #[test]
    fn funded_name_survives_failed_implicit_lookup_without_signing_authority() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut import = p.prepare_import(&[0; 16], &"x".repeat(16)).unwrap();
        let mut scan = Scan::with_lookup(import.targets(), |_, c, _| {
            let balance = |result| Lookup {
                result,
                used_backup: false,
            };
            if c.network.slug == "near" {
                (
                    balance(Err("unknown")),
                    Names {
                        balances: vec![
                            ("fixture.near".into(), balance(Ok(AtomicAmount(1)))),
                            ("empty.near".into(), balance(Ok(AtomicAmount(0)))),
                        ],
                        incomplete: true,
                    },
                )
            } else {
                (balance(Ok(AtomicAmount(0))), Names::default())
            }
        })
        .unwrap();
        while scan.poll(&mut import) < import.targets().len() {
            thread::yield_now();
        }
        let rows = import.progress();
        assert_eq!(rows.len(), 30);
        let near = rows.iter().find(|r| r.network.slug == "near").unwrap();
        assert_eq!(
            (near.done, near.total, near.state),
            (3, 3, ScanState::Partial)
        );
        assert_eq!(rows[0].state, ScanState::Empty);
        assert!(import.names_incomplete);
        assert_eq!(import.failures().count(), 1);
        assert_eq!(import.funded(), 1);
        p.save_funded(&import, MAIN, "Names").unwrap();
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert!(p.is_seed_wallet((MAIN, "Names")));
        assert_eq!(p.accounts()[0].address(), "fixture.near");
        assert!(p.accounts()[0].candidate().is_none());
        assert!(!p.accounts()[0].can_find_names());
        let near = p.accounts()[0].chain();
        let derived = p
            .derive_next((MAIN, "Names"), near, None, &"x".repeat(16))
            .unwrap();
        let index = p.save_derived(&derived).unwrap();
        assert!(p.accounts()[index].can_find_names());
        assert!(p.accounts()[index].candidate().is_some());
    }

    #[test]
    fn skip_discovery_saves_only_the_encrypted_wallet() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let password = Zeroizing::new("x".repeat(16));
        let import = p.prepare_import(&[0; 16], &password).unwrap();
        assert!(import.completed.iter().all(|done| !*done));
        p.save_empty_import(&import, MAIN, "Local").unwrap();
        assert!(p.save_empty_import(&import, MAIN, "Local").is_err());
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert!(p.is_seed_wallet((MAIN, "Local")) && p.accounts().is_empty());
    }

    #[test]
    fn imported_prices_share_markets_without_refreshing_balances() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let eth = NETWORKS.iter().find(|n| n.slug == "eth").unwrap();
        p.import(eth, format!("0x{}", "12".repeat(20))).unwrap();
        let mut import = p.prepare_import(&[0; 16], &"x".repeat(16)).unwrap();
        for i in 0..import.targets().len() {
            let amount = match import.targets()[i].network.slug {
                "eth" | "base" => 10u128.pow(18),
                "sol" => 1,
                _ => 0,
            };
            import.record(
                i,
                Lookup {
                    result: Ok(AtomicAmount(amount)),
                    used_backup: true,
                },
            );
        }
        let first = p.save_funded(&import, "Other", "Imported").unwrap();
        let targets = p.price_targets(p.accounts()[first].location());
        assert_eq!(targets.len(), 2);
        for target in targets {
            let Scope::Prices { market, .. } = &target.scope else {
                panic!("expected price only")
            };
            let result = match *market {
                "ethereum" => Ok((Quote(10_000_000_000_000), 123)),
                "solana" => Err("offline"),
                _ => panic!("unexpected market"),
            };
            let readings = Readings {
                stake: None,
                hyper: None,
                token_balance: None,
                balance: None,
                price: Lookup {
                    result,
                    used_backup: false,
                },
                previous: Some(Quote(5_000_000_000_000)),
            };
            let errors = p.apply(&target, readings).unwrap();
            assert_eq!(errors.is_empty(), *market == "ethereum");
        }
        assert!(p.accounts()[0].price().is_none());
        for a in &p.accounts()[first..] {
            assert_eq!(a.balance_status.backup, Some(true));
            assert!(a.balance().is_some());
            if a.chain().slug == "sol" {
                assert_eq!(a.price_status.success(), Some(false));
                assert!(a.price().is_none());
            } else {
                assert_eq!(a.price().unwrap().1, 123);
                assert!(a.change().is_some());
            }
        }
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(
            p.wallet_summary(("Other", "Imported")).0.as_deref(),
            Some("$20.00")
        );
    }

    #[test]
    fn one_password_across_groups_after_restart_and_anchor_removal() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let password = Zeroizing::new("x".repeat(20));
        let fund = |mut import: Import| {
            for i in 0..import.targets().len() {
                import.record(
                    i,
                    Lookup {
                        result: Ok(AtomicAmount(u128::from(i == 0))),
                        used_backup: false,
                    },
                );
            }
            import
        };
        let first = fund(p.prepare_import(&[0; 16], &password).unwrap());
        assert!(!p.has_vault());
        p.save_funded(&first, MAIN, "One").unwrap();
        assert!(p.save_funded(&first, "Other", "Two").is_err());
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert!(p.has_vault() && p.accounts()[0].cached_balance());
        assert!(p.prepare_import(&[1; 16], &"y".repeat(20)).is_err());
        let second = fund(p.prepare_import(&[1; 16], &password).unwrap());
        assert_ne!(first.sealed.salt, second.sealed.salt);
        p.save_funded(&second, "Other", "Two").unwrap();
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        for index in 0..2 {
            assert!(p.prove(index, &password, "challenge").is_ok());
        }
        p.delete_account(0).unwrap();
        p.delete_wallet(MAIN, "One").unwrap();
        assert_eq!(p.anchor(), Some(second.sealed.salt));
        assert!(p.prepare_import(&[2; 16], &"y".repeat(20)).is_err());
    }

    #[test]
    fn funded_only_migration_rollback_reopen_and_authentication() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import(near, "test-fixture.near".into()).unwrap();
        let profile = dir.path().join("watch.json");
        let original = fs::read(&profile).unwrap();
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        let mut password = Zeroizing::new([0u8; 24]);
        getrandom::fill(&mut *password).unwrap();
        let password = Zeroizing::new(
            password
                .iter()
                .map(|b| char::from(b % 26 + b'a'))
                .collect::<String>(),
        );
        let mut entropy = Zeroizing::new([0; 32]);
        getrandom::fill(&mut *entropy).unwrap();
        let mut import = p.prepare_import(&*entropy, &password).unwrap();
        let vault = filename(dir.path(), import.sealed.salt);
        assert!(!vault.exists());
        assert!(p.save_funded(&import, MAIN, "Tests").is_err());
        let mut scan = Scan::with_lookup(import.targets(), |i, _, _| {
            (
                Lookup {
                    result: match i {
                        0 => Ok(AtomicAmount(1)),
                        1 => Err("unavailable"),
                        _ => Ok(AtomicAmount(0)),
                    },
                    used_backup: false,
                },
                Names::default(),
            )
        })
        .unwrap();
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while scan.poll(&mut import) < import.targets().len() {
            assert!(std::time::Instant::now() < deadline);
            thread::yield_now();
        }
        assert_eq!(import.failures().count(), 1);
        assert_eq!(import.funded(), 1);
        assert_eq!(import.progress()[0].state, ScanState::Partial);
        assert!(!vault.exists());
        p.path = dir.path().join("blocked");
        fs::create_dir(&p.path).unwrap();
        assert!(p.save_funded(&import, MAIN, "Tests").is_err());
        assert!(!vault.exists());
        assert_eq!(p.accounts().len(), 1);
        assert!(fs::read(&profile).unwrap() == original);
        p.path = profile.clone();
        assert_eq!(p.save_funded(&import, MAIN, "Tests").unwrap(), 1);
        assert!(p.save_funded(&import, MAIN, "Tests").is_err());
        let bytes = fs::read(&vault).unwrap();
        assert_eq!(bytes.len(), SIZE);
        for file in [&bytes, &fs::read(&profile).unwrap()] {
            assert!(!file.windows(entropy.len()).any(|v| v == *entropy));
            assert!(
                !file
                    .windows(password.len())
                    .any(|v| v == password.as_bytes())
            );
        }
        assert_eq!(p.data.version, 7);
        // Simulate an older vault where only individual addresses carried the link.
        p.data.seeds.clear();
        p.data.version = 3;
        p.save().unwrap();
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.data.version, 6);
        assert!(p.is_seed_wallet((MAIN, "Tests")));
        p.add_group("Empty").unwrap();
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.data.version, 6);
        p.rename_wallet(MAIN, "Tests", "Renamed").unwrap();
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.data.version, 6);
        assert_eq!(p.accounts()[1].location(), (MAIN, "Renamed"));
        assert_eq!(p.accounts().len(), 2);
        assert!(p.accounts()[0].candidate().is_none());
        assert!(p.prove(1, &password, "challenge").is_ok());
        assert!(p.prove(1, "", "challenge").is_err());
        assert!(fs::read(&vault).unwrap() == bytes);
        let location = (MAIN, "Renamed");
        assert!(
            p.import_into(near, "other.near".into(), MAIN, "Renamed")
                .is_err()
        );
        let btc = NETWORKS.iter().find(|n| n.slug == "btc").unwrap();
        let next = p.derive_next(location, btc, None, &password).unwrap();
        assert_eq!(next.candidate().path, "m/84'/0'/0'/0/0");
        assert_eq!(p.accounts().len(), 2);
        let added = p.save_derived(&next).unwrap();
        assert!(p.save_derived(&next).is_err());
        assert!(p.accounts()[added].balance.is_none());
        assert_eq!(
            p.derive_next(location, btc, None, &password)
                .unwrap()
                .candidate()
                .path,
            "m/84'/0'/0'/0/1"
        );
        p.delete_account(added).unwrap();
        let mut corrupt = bytes;
        corrupt[24] ^= 1;
        fs::write(&vault, &corrupt).unwrap();
        assert!(p.prove(1, &password, "challenge").is_err());
        assert!(fs::read(&vault).unwrap() == corrupt);
        p.delete_account(1).unwrap();
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert!(p.is_seed_wallet(location));
        p.delete_wallet(MAIN, "Renamed").unwrap();
        assert!(!p.is_seed_wallet(location));
        assert!(p.save_derived(&next).is_err());
        import.funded.clear();
        assert!(
            import
                .results()
                .all(|(_, status)| status.contains("Unknown"))
        );
    }
}
