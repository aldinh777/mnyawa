//! User-confirmed discovery for a single saved NEAR implicit address.
use super::*;
use mnyawa_chains::near::{self, Names};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

impl Account {
    pub fn can_find_names(&self) -> bool {
        self.network == "near" && near::implicit(&self.address)
    }
}

pub struct NameLookup {
    result: mpsc::Receiver<Result<Names>>,
    source: Target,
    cancelled: Arc<AtomicBool>,
}

impl Drop for NameLookup {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

impl NameLookup {
    pub fn start(account: &Account) -> Result<Self> {
        if !account.can_find_names() {
            return Err("Select an implicit NEAR address.");
        }
        let network = account.chain();
        let id = account.address.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let (send, result) = mpsc::channel();
        std::thread::Builder::new()
            .spawn(move || {
                let names = Client::new().and_then(|client| {
                    client.near_names(network, &id, || stop.load(Ordering::Relaxed))
                });
                let _ = send.send(names);
            })
            .map_err(|_| "Cannot start NEAR name lookup")?;
        Ok(Self {
            result,
            source: account.target(),
            cancelled,
        })
    }

    pub fn poll(&self, p: &Profile) -> Option<Result<NameReview>> {
        match self.result.try_recv() {
            Ok(names) => Some(names.and_then(|names| p.review_names(&self.source, names))),
            Err(mpsc::TryRecvError::Empty) => None,
            Err(mpsc::TryRecvError::Disconnected) => Some(Err("NEAR name lookup interrupted")),
        }
    }
}

pub struct NameReview {
    source: Target,
    entries: Vec<Account>,
    pub failed: usize,
    pub skipped: usize,
    pub incomplete: bool,
}

impl NameReview {
    pub fn entries(&self) -> &[Account] {
        &self.entries
    }
}

impl Profile {
    fn review_names(&self, source: &Target, names: Names) -> Result<NameReview> {
        let a = self
            .accounts()
            .iter()
            .find(|a| source.matches(a) && a.can_find_names())
            .ok_or("Unknown NEAR account")?;
        let mut review = NameReview {
            source: source.clone(),
            entries: vec![],
            failed: 0,
            skipped: 0,
            incomplete: names.incomplete,
        };
        let mut seen: BTreeSet<_> = self
            .accounts()
            .iter()
            .filter(|a| a.network == "near")
            .map(|a| a.address.clone())
            .collect();
        for (address, lookup) in names.balances {
            let mut status = LookupStatus::default();
            let Ok(amount) = status.record(lookup) else {
                review.failed += 1;
                continue;
            };
            if amount.0 == 0 || !seen.insert(address.clone()) {
                review.skipped += 1;
                continue;
            }
            review.entries.push(Account {
                group: a.group.clone(),
                wallet: a.wallet.clone(),
                network: a.network.clone(),
                address,
                origin: None,
                stake: Default::default(),
                tokens: vec![],
                tokens_collapsed: false,
                hyper_missing: 0,
                selected_network: false,
                balance: Some(Snapshot::new(amount.0)),
                balance_status: status,
                price: None,
                price_status: LookupStatus::default(),
                previous: None,
            });
        }
        Ok(review)
    }

    pub fn save_names(&mut self, review: &mut NameReview) -> Result<usize> {
        let a = self
            .accounts()
            .iter()
            .find(|a| review.source.matches(a))
            .ok_or("Unknown NEAR account")?;
        if review.entries.is_empty() {
            return Err("No new funded NEAR names.");
        }
        for entry in &mut review.entries {
            if a.location() != entry.location()
                || self
                    .accounts()
                    .iter()
                    .any(|old| old.network == "near" && old.address == entry.address)
            {
                return Err("Wallet changed. Check names again.");
            }
            entry.price = a.price.clone();
            entry.price_status = a.price_status;
            entry.previous = a.previous.as_ref().map(|q| Quote(q.0));
        }
        let start = self.data.accounts.len();
        let prior = self.data.version;
        self.data.version = prior.max(7);
        self.data.accounts.append(&mut review.entries);
        if let Err(e) = self.save() {
            review.entries = self.data.accounts.split_off(start);
            self.data.version = prior;
            return Err(e);
        }
        Ok(start)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn review_and_save_only_new_funded_names_in_the_source_wallet() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let n = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        let a = p
            .import_into(n, "07".repeat(32), "Group", "Wallet")
            .unwrap();
        let other = p.import(n, "saved.near".into()).unwrap();
        assert!(!p.accounts()[other].can_find_names());
        let (send, result) = mpsc::channel();
        let job = NameLookup {
            result,
            source: p.accounts()[a].target(),
            cancelled: Arc::default(),
        };
        assert!(job.poll(&p).is_none());
        let balance = |result| Lookup {
            result,
            used_backup: false,
        };
        let names = Names {
            incomplete: true,
            balances: vec![
                ("empty.near".into(), balance(Ok(AtomicAmount(0)))),
                ("saved.near".into(), balance(Ok(AtomicAmount(1)))),
                ("failed.near".into(), balance(Err("offline"))),
                ("first.near".into(), balance(Ok(AtomicAmount(2)))),
                ("second.near".into(), balance(Ok(AtomicAmount(3)))),
            ],
        };
        assert!(send.send(Ok(names)).is_ok());
        let mut review = job.poll(&p).unwrap().unwrap();
        assert!(review.incomplete);
        assert_eq!(
            (review.entries().len(), review.skipped, review.failed),
            (2, 2, 1)
        );
        assert_eq!(p.accounts().len(), 2);
        let path = p.path.clone();
        p.path = dir.path().join("missing/watch.json");
        assert_eq!(p.save_names(&mut review), Err(SAVE));
        assert_eq!(p.accounts().len(), 2);
        p.path = path;
        assert_eq!(p.save_names(&mut review), Ok(2));
        assert!(p.save_names(&mut review).is_err());
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.accounts()[2].address(), "first.near");
        assert_eq!(p.accounts()[3].address(), "second.near");
        for entry in &p.accounts()[2..] {
            assert_eq!(entry.location(), ("Group", "Wallet"));
            assert!(entry.cached_balance() && entry.candidate().is_none());
        }
        let stop = job.cancelled.clone();
        drop(job);
        assert!(stop.load(Ordering::Relaxed));
    }
}
