//! Versioned, local watch-only profile. No key material or trusted endpoints.
use mnyawa_chains::{Client, Lookup, MarketChange, NETWORKS, Network, Quote, valuation};
use mnyawa_domain::AtomicAmount;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "Cannot read watch profile. Existing file left untouched.";
const SAVE: &str = "Cannot save watch profile. Check local storage.";
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Snapshot {
    value: String,
    time: u64,
}
impl Snapshot {
    fn new(value: u128) -> Self {
        Self {
            value: value.to_string(),
            time: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        }
    }
    fn number(&self) -> u128 {
        self.value.parse().expect("validated snapshot")
    }
}
/// Latest provider attempts in this session, independent of cached readings.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct LookupStatus {
    pub primary: Option<bool>,
    pub backup: Option<bool>,
}
impl LookupStatus {
    fn record<T>(&mut self, lookup: Lookup<T>) -> Result<T> {
        self.primary = Some(!lookup.used_backup && lookup.result.is_ok());
        self.backup = lookup.used_backup.then_some(lookup.result.is_ok());
        lookup.result
    }
    pub fn success(self) -> Option<bool> {
        self.backup.or(self.primary)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    #[serde(default)]
    group: String,
    #[serde(default)]
    wallet: String,
    network: String,
    address: String,
    #[serde(skip_serializing)]
    balance: Option<Snapshot>,
    #[serde(skip_serializing)]
    price: Option<Snapshot>,
    #[serde(skip)]
    previous: Option<Quote>,
    #[serde(skip)]
    pub balance_status: LookupStatus,
    #[serde(skip)]
    pub price_status: LookupStatus,
}
pub use mnyawa_domain::{MAIN, NAME_LIMIT, WATCH_ONLY, compact_balance, valid_name};

impl Account {
    pub fn location(&self) -> (&str, &str) {
        (&self.group, &self.wallet)
    }
    pub fn chain(&self) -> &'static Network {
        NETWORKS
            .iter()
            .find(|n| n.slug == self.network)
            .expect("validated network")
    }
    pub fn address(&self) -> &str {
        &self.address
    }
    pub fn balance(&self) -> Option<(String, u64)> {
        self.balance.as_ref().map(|v| {
            (
                AtomicAmount(v.number()).display_units(self.chain().decimals),
                v.time,
            )
        })
    }
    pub fn price(&self) -> Option<(String, u64)> {
        self.price
            .as_ref()
            .map(|v| (Quote(v.number()).display(), v.time))
    }
    pub fn unit_price(&self) -> Option<String> {
        Some(Quote(self.price.as_ref()?.number()).unit_price())
    }
    pub fn change(&self) -> Option<MarketChange> {
        let current = Quote(self.price.as_ref()?.number());
        let previous = Quote(self.previous.as_ref()?.0);
        match self.balance.as_ref().map(Snapshot::number) {
            Some(amount) if amount > 0 => MarketChange::holdings(std::iter::once((
                AtomicAmount(amount),
                self.chain().decimals,
                current,
                previous,
            ))),
            balance => {
                let mut change = MarketChange::price(current, previous)?;
                if balance == Some(0) {
                    change.usd = Some("$0.00".into());
                }
                Some(change)
            }
        }
    }
    fn holding(&self) -> Option<(AtomicAmount, u8, Quote)> {
        Some((
            AtomicAmount(self.balance.as_ref()?.number()),
            self.chain().decimals,
            Quote(self.price.as_ref()?.number()),
        ))
    }
    pub fn usd_balance(&self) -> Option<String> {
        let (amount, decimals, price) = self.holding()?;
        Some(mnyawa_chains::usd_balance(amount, decimals, &price))
    }
    pub fn value(&self) -> Option<String> {
        let (amount, decimals, price) = self.holding()?;
        Some(valuation(amount, decimals, &price))
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    version: u8,
    accounts: Vec<Account>,
}

/// One immutable target for a background request. Never include this in logs.
#[derive(Clone, PartialEq, Eq)]
pub struct Target {
    slug: &'static str,
    address: String,
}

pub struct Readings {
    balance: Lookup<AtomicAmount>,
    price: Lookup<(Quote, u64)>,
    previous: Option<Quote>,
}

impl Account {
    pub fn target(&self) -> Target {
        Target {
            slug: self.chain().slug,
            address: self.address.clone(),
        }
    }
}

impl Target {
    pub fn matches(&self, account: &Account) -> bool {
        self.slug == account.network && self.address == account.address
    }
    pub fn fetch(&self) -> Result<Readings> {
        let client = Client::new()?;
        let n = NETWORKS
            .iter()
            .find(|n| n.slug == self.slug)
            .ok_or("Unknown network")?;
        let balance = client.balance_lookup(n, &self.address);
        let price = client.price_lookup(n);
        let previous = price.result.as_ref().ok().and_then(|(_, time)| {
            client
                .previous_price(n, *time, price.used_backup)
                .map(|(q, _)| q)
        });
        Ok(Readings {
            balance,
            price,
            previous,
        })
    }
}

pub struct Profile {
    path: PathBuf,
    data: Data,
    _lock: File,
}

impl Profile {
    pub fn open(dir: &Path) -> Result<Self> {
        fs::create_dir_all(dir).map_err(|_| SAVE)?;
        let lock = File::options()
            .create(true)
            .write(true)
            .truncate(false)
            .open(dir.join("watch.lock"))
            .map_err(|_| SAVE)?;
        lock.try_lock()
            .map_err(|_| "Cannot lock profile. Close other instances first.")?;
        let path = dir.join("watch.json");
        let mut data: Data = match File::open(&path) {
            Ok(f) => serde_json::from_reader(f).map_err(|_| INVALID)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Data {
                version: 2,
                accounts: vec![],
            },
            Err(_) => return Err(INVALID),
        };
        if data.version == 1 {
            for account in &mut data.accounts {
                if !account.group.is_empty() || !account.wallet.is_empty() {
                    return Err(INVALID);
                }
                account.group = MAIN.into();
                account.wallet = WATCH_ONLY.into();
            }
            data.version = 2;
        }
        if data.version != 2 {
            return Err(INVALID);
        }
        for a in &mut data.accounts {
            if !valid_name(&a.group)
                || !valid_name(&a.wallet)
                || !NETWORKS
                    .iter()
                    .any(|n| n.slug == a.network && n.validate(&a.address))
            {
                return Err(INVALID);
            }
            for s in a.balance.iter().chain(&a.price) {
                if s.value.parse::<u128>().is_err() {
                    return Err(INVALID);
                }
            }
            // Legacy snapshots are never shown as live data.
            a.balance = None;
            a.price = None;
        }
        Ok(Self {
            path,
            data,
            _lock: lock,
        })
    }
    pub fn accounts(&self) -> &[Account] {
        &self.data.accounts
    }
    pub fn portfolio_usd(&self) -> (Option<String>, usize) {
        let mut missing = 0;
        let holdings = self.accounts().iter().filter_map(|account| {
            let holding = account.holding();
            if holding.is_none() {
                missing += 1;
            }
            holding
        });
        (mnyawa_chains::total_usd(holdings), missing)
    }

    pub fn wallet_summary(
        &self,
        location: (&str, &str),
    ) -> (Option<String>, usize, Option<MarketChange>) {
        let accounts = self.accounts().iter().filter(|a| a.location() == location);
        let mut missing = 0;
        let total = mnyawa_chains::total_usd(accounts.clone().filter_map(|a| {
            let value = a.holding();
            missing += usize::from(value.is_none());
            value
        }));
        let mut complete = missing == 0;
        let change = MarketChange::holdings(accounts.filter_map(|a| {
            let (amount, decimals, now) = a.holding()?;
            if amount.0 == 0 {
                return None;
            }
            if a.previous.is_none() {
                complete = false;
            }
            Some((amount, decimals, now, Quote(a.previous.as_ref()?.0)))
        }));
        (total, missing, change.filter(|_| complete))
    }

    /// Each row holds the profile indices for one watched account's networks.
    pub fn wallet_rows(&self, location: (&str, &str)) -> Vec<Vec<usize>> {
        let mut rows: Vec<Vec<usize>> = Vec::new();
        let mut evm = std::collections::BTreeMap::new();
        for (i, account) in self.accounts().iter().enumerate() {
            if account.location() != location {
                continue;
            }
            let row = if account.chain().is_evm() {
                *evm.entry(account.address().to_ascii_lowercase())
                    .or_insert(rows.len())
            } else {
                rows.len()
            };
            if row == rows.len() {
                rows.push(vec![]);
            }
            rows[row].push(i);
        }
        rows
    }

    pub fn account_entries(&self, index: usize) -> Result<Vec<usize>> {
        let account = self.accounts().get(index).ok_or("Unknown account")?;
        self.wallet_rows(account.location())
            .into_iter()
            .find(|row| row.contains(&index))
            .ok_or("Unknown account")
    }

    pub fn rename_group(&mut self, old: &str, new: &str) -> Result<()> {
        if !valid_name(new) {
            return Err("Invalid group name. Use 1–18 characters without spaces at the ends.");
        }
        if !self.accounts().iter().any(|a| a.group == old) {
            return Err("Unknown group");
        }
        if old == new {
            return Ok(());
        }
        if self.accounts().iter().any(|a| a.group == new) {
            return Err("Group already exists. Choose another name.");
        }
        for a in &mut self.data.accounts {
            if a.group == old {
                a.group = new.into();
            }
        }
        if let Err(error) = self.save() {
            for a in &mut self.data.accounts {
                if a.group == new {
                    a.group = old.into();
                }
            }
            return Err(error);
        }
        Ok(())
    }

    pub fn delete_account(&mut self, index: usize) -> Result<()> {
        let entries = self.account_entries(index)?;
        let mut removed = Vec::with_capacity(entries.len());
        for i in entries.into_iter().rev() {
            removed.push((i, self.data.accounts.remove(i)));
        }
        if let Err(error) = self.save() {
            for (i, account) in removed.into_iter().rev() {
                self.data.accounts.insert(i, account);
            }
            return Err(error);
        }
        Ok(())
    }

    fn save(&self) -> Result<()> {
        let mut f =
            tempfile::NamedTempFile::new_in(self.path.parent().unwrap()).map_err(|_| SAVE)?;
        serde_json::to_writer(&mut f, &self.data).map_err(|_| SAVE)?;
        f.as_file().sync_all().map_err(|_| SAVE)?;
        f.persist(&self.path).map_err(|_| SAVE)?;
        Ok(())
    }
    pub fn import(&mut self, n: &Network, address: String) -> Result<usize> {
        self.import_into(n, address, MAIN, WATCH_ONLY)
    }

    pub fn import_into(
        &mut self,
        n: &Network,
        address: String,
        group: &str,
        wallet: &str,
    ) -> Result<usize> {
        if !valid_name(group) || !valid_name(wallet) {
            return Err("Invalid group or wallet name");
        }
        if !n.validate(&address) {
            return Err("Invalid address");
        }
        if self
            .data
            .accounts
            .iter()
            .any(|a| a.network == n.slug && n.same_address(&a.address, &address))
        {
            return Err("Already watching this address on this network");
        }
        self.data.accounts.push(Account {
            group: group.into(),
            wallet: wallet.into(),
            network: n.slug.to_string(),
            address,
            balance: None,
            price: None,
            previous: None,
            balance_status: LookupStatus::default(),
            price_status: LookupStatus::default(),
        });
        if let Err(e) = self.save() {
            self.data.accounts.pop();
            return Err(e);
        }
        Ok(self.data.accounts.len() - 1)
    }
    pub fn refresh(&mut self, index: usize) -> Result<Vec<&'static str>> {
        let target = self
            .accounts()
            .get(index)
            .ok_or("Unknown account")?
            .target();
        let readings = target.fetch()?;
        self.apply(&target, readings)
    }

    pub fn apply(&mut self, target: &Target, readings: Readings) -> Result<Vec<&'static str>> {
        let account = self
            .data
            .accounts
            .iter_mut()
            .find(|a| target.matches(a))
            .ok_or("Unknown account")?;
        let mut errors = vec![];
        match account.balance_status.record(readings.balance) {
            Ok(v) => account.balance = Some(Snapshot::new(v.0)),
            Err(e) => {
                account.balance = None;
                errors.push("Balance update failed");
                errors.push(e)
            }
        }
        match account.price_status.record(readings.price) {
            Ok((v, time)) => {
                account.previous = readings.previous;
                account.price = Some(Snapshot {
                    value: v.0.to_string(),
                    time,
                })
            }
            Err(e) => {
                account.price = None;
                account.previous = None;
                errors.push("USD price update failed");
                errors.push(e)
            }
        }
        Ok(errors)
    }

    #[cfg(test)]
    fn refresh_with(
        &mut self,
        index: usize,
        balance: impl FnOnce(&Network, &str) -> Lookup<AtomicAmount>,
        price: impl FnOnce(&Network) -> Lookup<(Quote, u64)>,
    ) -> Result<Vec<&'static str>> {
        let a = &self.accounts()[index];
        self.apply(
            &a.target(),
            Readings {
                balance: balance(a.chain(), a.address()),
                price: price(a.chain()),
                previous: None,
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn primary<T>(result: Result<T>) -> Lookup<T> {
        Lookup {
            result,
            used_backup: false,
        }
    }
    #[test]
    fn migrates_labels_and_discards_legacy_readings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("watch.json");
        let old = br#"{"version":1,"accounts":[{"network":"near","address":"sample-fixture.near","balance":{"value":"42","time":10},"price":{"value":"1000000000000","time":20}}]}"#;
        fs::write(&path, old).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.accounts()[0].location(), ("Main", "Watch Only"));
        let near = p.accounts()[0].chain();
        assert!(
            p.import_into(near, "sample-fixture.near".into(), "Other", "Test")
                .is_err()
        );
        assert_eq!(fs::read(&path).unwrap(), old);
        p.import_into(near, "second-fixture.near".into(), "Other", "Test")
            .unwrap();
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert!(p.accounts()[0].balance().is_none());
        assert!(p.accounts()[0].price().is_none());
        assert_eq!(p.accounts()[1].location(), ("Other", "Test"));
        let data: serde_json::Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(data["version"], 2);
    }

    #[test]
    fn rejects_unsafe_group_without_rewriting_profile() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("watch.json");
        let bytes = br#"{"version":2,"accounts":[{"group":"bad\nname","wallet":"Test","network":"near","address":"sample-fixture.near"}]}"#;
        fs::write(&path, bytes).unwrap();
        assert!(Profile::open(dir.path()).is_err());
        assert_eq!(fs::read(path).unwrap(), bytes);
    }

    #[test]
    fn rejects_group_merges_and_rolls_back_failed_renames() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import(near, "sample-fixture.near".into()).unwrap();
        p.import_into(near, "second-fixture.near".into(), "Other", WATCH_ONLY)
            .unwrap();
        let path = p.path.clone();
        let before = fs::read(&path).unwrap();
        for invalid in ["", "bad/name", "Other"] {
            assert!(p.rename_group(MAIN, invalid).is_err());
        }
        p.path = dir.path().join("missing/watch.json");
        assert_eq!(p.rename_group(MAIN, "Savings"), Err(SAVE));
        assert_eq!(p.accounts()[0].location().0, MAIN);
        assert_eq!(p.accounts()[1].location().0, "Other");
        assert_eq!(fs::read(path).unwrap(), before);
    }

    #[test]
    fn failed_deletion_restores_order_and_preserves_disk() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let address = format!("0x{}", "12".repeat(20));
        for slug in ["eth", "arb", "base"] {
            let n = NETWORKS.iter().find(|n| n.slug == slug).unwrap();
            let group = if slug == "arb" { "Other" } else { MAIN };
            p.import_into(n, address.clone(), group, WATCH_ONLY)
                .unwrap();
        }
        let path = p.path.clone();
        let before = fs::read(&path).unwrap();
        p.path = dir.path().join("missing/watch.json");
        assert_eq!(p.delete_account(2), Err(SAVE));
        assert_eq!(p.account_entries(2).unwrap(), [0, 2]);
        assert_eq!(p.accounts()[0].chain().slug, "eth");
        assert_eq!(fs::read(&path).unwrap(), before);
        p.path = path;
        p.delete_account(2).unwrap();
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.accounts().len(), 1);
        assert_eq!(p.accounts()[0].chain().slug, "arb");
    }

    #[test]
    fn portfolio_adds_across_wallets_before_rounding() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let address = format!("0x{}", "12".repeat(20));
        for (slug, wallet, address) in [
            ("eth", "One", address.clone()),
            ("near", "Two", "sample-fixture.near".into()),
            ("base", "One", address),
        ] {
            let n = NETWORKS.iter().find(|n| n.slug == slug).unwrap();
            let i = p.import_into(n, address, MAIN, wallet).unwrap();
            assert_eq!(p.portfolio_usd().1, 1);
            let amount = 4 * 10u128.pow(u32::from(n.decimals) - 3);
            p.refresh_with(
                i,
                |_, _| primary(Ok(AtomicAmount(amount))),
                |_| primary(Ok((Quote(1_000_000_000_000), 123))),
            )
            .unwrap();
            assert_eq!(p.accounts()[i].usd_balance().as_deref(), Some("<$0.01"));
        }
        assert_eq!(p.portfolio_usd(), (Some("$0.01".into()), 0));
        p.delete_account(0).unwrap();
        assert_eq!(p.portfolio_usd(), (Some("<$0.01".into()), 0));
    }

    #[test]
    fn live_readings_clear_on_failure_and_reopen() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let n = NETWORKS.iter().find(|n| n.slug == "base").unwrap();
        let i = p.import(n, format!("0x{}", "10".repeat(20))).unwrap();
        assert!(Profile::open(dir.path()).is_err());
        p.refresh_with(
            i,
            |_, _| primary(Ok(AtomicAmount(1_500_000_000_000_000_000))),
            |_| primary(Ok((Quote(2_000_000_000_000), 123))),
        )
        .unwrap();
        assert_eq!(p.accounts()[0].value().unwrap(), "3.00");
        let errors = p
            .refresh_with(
                i,
                |_, _| primary(Err("offline")),
                |_| Lookup {
                    result: Ok((Quote(3_000_000_000_000), 456)),
                    used_backup: true,
                },
            )
            .unwrap();
        assert!(errors.contains(&"offline"));
        assert_eq!(p.accounts()[i].balance_status.success(), Some(false));
        assert_eq!(
            p.accounts()[i].price_status,
            LookupStatus {
                primary: Some(false),
                backup: Some(true)
            }
        );
        assert_eq!(p.accounts()[i].price_status.success(), Some(true));
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.accounts()[i].price_status, LookupStatus::default());
        assert_eq!(p.accounts()[i].balance_status, LookupStatus::default());
        assert!(p.accounts()[0].value().is_none());
        p.refresh_with(
            i,
            |_, _| primary(Ok(AtomicAmount(0))),
            |_| primary(Err("timeout")),
        )
        .unwrap();
        assert!(p.accounts()[0].price().is_none());
        assert!(p.accounts()[0].value().is_none());
    }

    #[test]
    fn wallet_summary_is_scoped_and_never_pairs_a_new_quote_with_old_history() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import_into(near, "other.near".into(), MAIN, "Other")
            .unwrap();
        let i = p.import(near, "current.near".into()).unwrap();
        let target = p.accounts()[i].target();
        let readings = |previous| Readings {
            price: primary(Ok((Quote(90_000_000_000_000), 100_000))),
            balance: primary(Ok(AtomicAmount(2 * 10u128.pow(24)))),
            previous,
        };
        p.delete_account(0).unwrap();
        p.apply(&target, readings(Some(Quote(100_000_000_000_000))))
            .unwrap();
        p.import_into(near, "other.near".into(), MAIN, "Other")
            .unwrap();
        let (value, missing, change) = p.wallet_summary((MAIN, WATCH_ONLY));
        assert_eq!(value.as_deref(), Some("$180.00"));
        assert_eq!(missing, 0);
        let change = change.unwrap();
        assert_eq!(change.usd.as_deref(), Some("-$20.00"));
        assert_eq!(change.percent, "-10.00%");
        assert_eq!(p.accounts()[0].change().unwrap().percent, change.percent);
        let saved = fs::read_to_string(dir.path().join("watch.json")).unwrap();
        assert!(!saved.contains("balance") && !saved.contains("price"));
        p.apply(&target, readings(None)).unwrap();
        assert!(p.wallet_summary((MAIN, WATCH_ONLY)).2.is_none());
        assert!(p.accounts()[0].change().is_none());
        assert_eq!(p.accounts()[0].unit_price().as_deref(), Some("$90.00"));
        p.delete_account(0).unwrap();
        assert!(p.apply(&target, readings(None)).is_err());
        assert!(p.accounts()[0].price().is_none());
    }
}
