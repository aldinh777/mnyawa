//! Versioned, local watch-only profile. No key material or trusted endpoints.
pub mod names;
mod staking;
pub mod tokens;
use tokens::Token;
pub mod vault;
use mnyawa_chains::{Client, Lookup, MarketChange, NETWORKS, Network, Quote, valuation};
use mnyawa_domain::AtomicAmount;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

type Result<T> = std::result::Result<T, &'static str>;
const INVALID: &str = "Cannot read watch profile. Existing file left untouched.";
const SAVE: &str = "Cannot save watch profile. Check local storage.";
#[derive(Clone, Serialize, Deserialize)]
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
    #[serde(default, skip_serializing_if = "staking::Stake::empty")]
    stake: staking::Stake,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    tokens: Vec<Token>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    tokens_collapsed: bool,
    #[serde(skip)]
    hyper_missing: usize,
    #[serde(default)]
    group: String,
    #[serde(default)]
    wallet: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    origin: Option<vault::Origin>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    selected_network: bool,
    network: String,
    address: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    balance: Option<Snapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    price: Option<Snapshot>,
    #[serde(skip)]
    previous: Option<Quote>,
    #[serde(skip)]
    pub balance_status: LookupStatus,
    #[serde(skip)]
    pub price_status: LookupStatus,
}
pub use mnyawa_domain::{MAIN, NAME_LIMIT, WATCH_ONLY, compact_balance, valid_name};

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum PortfolioGroup {
    Evm(String),
    Near,
}

impl Account {
    fn portfolio_group(&self) -> Option<PortfolioGroup> {
        if self.network == "near" {
            Some(PortfolioGroup::Near)
        } else if self.chain().is_evm() {
            Some(PortfolioGroup::Evm(self.address.to_ascii_lowercase()))
        } else {
            None
        }
    }

    pub fn location(&self) -> (&str, &str) {
        (&self.group, &self.wallet)
    }
    pub fn chain(&self) -> &'static Network {
        NETWORKS
            .iter()
            .find(|n| n.slug == self.network)
            .expect("validated network")
    }
    pub fn derivation_path(&self) -> Option<&str> {
        self.origin.as_ref().map(|origin| origin.path.as_str())
    }
    pub fn address(&self) -> &str {
        &self.address
    }
    pub fn cached_balance(&self) -> bool {
        self.balance.is_some() && self.balance_status.success() != Some(true)
    }
    pub fn cached_price(&self) -> bool {
        self.price.is_some() && self.price_status.success() != Some(true)
    }
    pub fn cached(&self) -> bool {
        self.cached_balance() || self.cached_price() || self.stake_cached()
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
type WalletId = (String, String);

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct WalletMenu {
    active: Option<WalletId>,
    order: Vec<WalletId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    group_order: Vec<String>,
}

impl WalletMenu {
    fn empty(&self) -> bool {
        self.active.is_none() && self.order.is_empty() && self.group_order.is_empty()
    }
    fn labels(&mut self) -> impl Iterator<Item = &mut WalletId> {
        self.order.iter_mut().chain(&mut self.active)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    #[serde(default, skip_serializing_if = "WalletMenu::empty")]
    menu: WalletMenu,
    version: u8,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    groups: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    wallets: BTreeSet<(String, String)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    seeds: Vec<vault::SeedWallet>,
    accounts: Vec<Account>,
}

/// One immutable target for a background request. Never include this in logs.
#[derive(Clone, PartialEq, Eq)]
pub struct Target {
    slug: &'static str,
    scope: Scope,
}

#[derive(Clone, PartialEq, Eq)]
enum Scope {
    Address(String, Option<String>),
    Token {
        owner: String,
        id: String,
    },
    Prices {
        group: String,
        wallet: String,
        market: &'static str,
    },
}

pub struct Readings {
    hyper: Option<mnyawa_chains::hyperliquid::Balances>,
    stake: Option<Result<AtomicAmount>>,
    token_balance: Option<Lookup<mnyawa_chains::token::TokenBalance>>,
    balance: Option<Lookup<AtomicAmount>>,
    price: Lookup<(Quote, u64)>,
    previous: Option<Quote>,
}

impl Account {
    pub fn target(&self) -> Target {
        Target {
            slug: self.chain().slug,
            scope: if self.network == "xmr" {
                Scope::Prices {
                    group: self.group.clone(),
                    wallet: self.wallet.clone(),
                    market: self.chain().market_id(),
                }
            } else {
                Scope::Address(self.address.clone(), None)
            },
        }
    }
}

impl Target {
    pub fn matches(&self, account: &Account) -> bool {
        match &self.scope {
            Scope::Token { owner, id } => {
                self.slug == account.network
                    && *owner == account.address
                    && account.tokens.iter().any(|t| t.id() == id)
            }
            Scope::Address(address, id) => {
                self.slug == account.network
                    && *address == account.address
                    && id.as_ref().is_none_or(|v| v == account.stake_id())
            }
            Scope::Prices {
                group,
                wallet,
                market,
            } => account.location() == (group, wallet) && account.chain().market_id() == *market,
        }
    }
    pub fn fetch(&self) -> Result<Readings> {
        let client = Client::new()?;
        let n = NETWORKS
            .iter()
            .find(|n| n.slug == self.slug)
            .ok_or("Unknown network")?;
        if let Scope::Token { owner, id } = &self.scope {
            let values = client.token(n, owner, id, false)?;
            return Ok(Readings {
                balance: None,
                stake: None,
                hyper: None,
                token_balance: Some(values.balance),
                price: Lookup {
                    result: values.price,
                    used_backup: false,
                },
                previous: values.previous.map(|(q, _)| q),
            });
        }
        std::thread::scope(|scope| {
            let balance = match &self.scope {
                Scope::Address(address, id) => Some(scope.spawn(|| match id {
                    Some(id) => {
                        let (balance, stake, hyper) = client.portfolio_balance(n, address, id);
                        (Some(balance), Some(stake), hyper)
                    }
                    None => (Some(client.balance_lookup(n, address)), None, None),
                })),
                Scope::Prices { .. } | Scope::Token { .. } => None,
            };
            let price = client.price_lookup(n);
            let previous = price.result.as_ref().ok().and_then(|(_, time)| {
                client
                    .previous_price(n, *time, price.used_backup)
                    .map(|(q, _)| q)
            });
            let (balance, stake, hyper) = balance
                .map(|job| job.join().map_err(|_| "Balance lookup failed"))
                .transpose()?
                .unwrap_or_default();
            Ok(Readings {
                stake,
                hyper,
                token_balance: None,
                balance,
                price,
                previous,
            })
        })
    }
}

pub struct WalletEntry<'a> {
    pub group: &'a str,
    pub name: &'a str,
    pub account: Option<usize>,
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
                menu: WalletMenu::default(),
                groups: BTreeSet::new(),
                wallets: BTreeSet::new(),
                seeds: vec![],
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
        if !matches!(data.version, 2..=17)
            || (data.version < 11 && !data.menu.group_order.is_empty())
            || (data.version < 10 && !data.menu.empty())
            || (data.version < 6 && !data.seeds.is_empty())
            || (data.version < 5 && !data.wallets.is_empty())
            || data
                .wallets
                .iter()
                .any(|(g, w)| !valid_name(g) || !valid_name(w))
            || (data.version < 4 && !data.groups.is_empty())
            || data.groups.iter().any(|name| !valid_name(name))
        {
            return Err(INVALID);
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let valid_time = |s: &Snapshot| s.time > 0 && s.time <= now.saturating_add(300);
        let mut unique_stakes = BTreeSet::new();
        let mut selections = BTreeSet::new();
        let mut xmr_addresses = BTreeSet::new();
        let mut xmr_wallets = BTreeSet::new();
        for a in &mut data.accounts {
            if !valid_name(&a.group)
                || !valid_name(&a.wallet)
                || if a.network == "xmr" {
                    data.version < 12
                        || !vault::monero::valid(a)
                        || !xmr_addresses.insert(a.address.clone())
                        || !xmr_wallets.insert((a.group.clone(), a.wallet.clone()))
                } else {
                    a.origin.as_ref().is_some_and(|o| o.monero.is_some())
                        || !NETWORKS
                            .iter()
                            .any(|n| n.slug == a.network && n.validate(&a.address))
                }
            {
                return Err(INVALID);
            }
            a.validate_tokens(data.version, valid_time)?;
            if !a.stake.empty() && (data.version < 14 || !a.chain().valid_stake_id(a.stake_id())) {
                return Err(INVALID);
            }
            if matches!(a.network.as_str(), "eth" | "avax" | "icp")
                && !a.stake_id().is_empty()
                && !unique_stakes.insert((a.chain().slug, a.stake_id().to_ascii_lowercase()))
            {
                return Err(INVALID);
            }
            if a.network == "icp" && !unique_stakes.insert(("icp", a.address.to_ascii_lowercase()))
            {
                return Err(INVALID);
            }
            if let Some(v) = &a.stake.balance
                && (!valid_time(v) || v.value.parse::<u128>().ok().is_none_or(|u| u == 0))
            {
                return Err(INVALID);
            }
            if a.selected_network {
                let group = a.portfolio_group().ok_or(INVALID)?;
                if data.version < 8
                    || (group == PortfolioGroup::Near && data.version < 9)
                    || !selections.insert((&a.group, &a.wallet, group))
                {
                    return Err(INVALID);
                }
            }
            if let Some(origin) = &a.origin
                && (data.version < 3
                    || (a.network != "xmr"
                        && !mnyawa_chains::recovery::valid_path(a.chain(), &origin.path)))
            {
                return Err(INVALID);
            }
            for s in a.balance.iter().chain(&a.price) {
                if s.value.parse::<u128>().is_err() {
                    return Err(INVALID);
                }
            }
            // Older versions did not maintain a persistent cache.
            if data.version < 7 {
                a.balance = None;
                a.price = None;
            } else {
                a.balance = a.balance.take().filter(valid_time);
                a.price = a.price.take().filter(|s| valid_time(s) && s.number() > 0);
            }
        }
        vault::validate_sources(&mut data)?;
        if !data.menu.empty() {
            let locations: BTreeSet<_> = data
                .accounts
                .iter()
                .map(Account::location)
                .chain(data.wallets.iter().map(|(g, w)| (g.as_str(), w.as_str())))
                .collect();
            let mut groups: BTreeSet<_> = data
                .groups
                .iter()
                .map(String::as_str)
                .chain(locations.iter().map(|(g, _)| *g))
                .collect();
            if data
                .menu
                .group_order
                .iter()
                .any(|g| !groups.remove(g.as_str()))
            {
                return Err(INVALID);
            }
            let mut seen = BTreeSet::new();
            for (g, w) in &data.menu.order {
                if !locations.contains(&(g.as_str(), w.as_str())) || !seen.insert((g, w)) {
                    return Err(INVALID);
                }
            }
            if let Some((g, w)) = &data.menu.active
                && !locations.contains(&(g.as_str(), w.as_str()))
            {
                return Err(INVALID);
            }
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
        let holdings = self
            .accounts()
            .iter()
            .flat_map(Account::holdings)
            .filter_map(|(holding, _)| {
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
        let accounts = self
            .accounts()
            .iter()
            .filter(|a| a.location() == location)
            .flat_map(Account::holdings);
        let mut missing = 0;
        let total = mnyawa_chains::total_usd(accounts.clone().filter_map(|(value, _)| {
            missing += usize::from(value.is_none());
            value
        }));
        let mut complete = missing == 0;
        let change = MarketChange::holdings(accounts.filter_map(|(holding, previous)| {
            let (amount, decimals, now) = holding?;
            if amount == mnyawa_chains::BigUint::default() {
                return None;
            }
            if previous.is_none() {
                complete = false;
            }
            Some((amount, decimals, now, previous?))
        }));
        (total, missing, change.filter(|_| complete))
    }

    /// Group EVM chains by address and NEAR addresses by wallet for display.
    pub fn wallet_rows(&self, location: (&str, &str)) -> Vec<Vec<usize>> {
        let mut rows: Vec<Vec<usize>> = Vec::new();
        let mut grouped = BTreeMap::new();
        for (i, account) in self.accounts().iter().enumerate() {
            if account.location() != location {
                continue;
            }
            let row = match account.portfolio_group() {
                Some(key) => *grouped.entry(key).or_insert(rows.len()),
                None => rows.len(),
            };
            if row == rows.len() {
                rows.push(vec![]);
            }
            rows[row].push(i);
        }
        let value = |indices: &[usize]| {
            std::cmp::Reverse(mnyawa_chains::usd_order(
                indices
                    .iter()
                    .flat_map(|&i| self.accounts()[i].holdings())
                    .filter_map(|(value, _)| value),
            ))
        };
        for row in &mut rows {
            row.sort_by_cached_key(|i| value(std::slice::from_ref(i)));
        }
        rows.sort_by_cached_key(|row| value(row));
        rows
    }

    /// Restore the selected member independently of its current USD rank.
    pub fn preferred_network(&self, index: usize) -> usize {
        let Some(a) = self.accounts().get(index) else {
            return index;
        };
        let Some(group) = a.portfolio_group() else {
            return index;
        };
        self.accounts()
            .iter()
            .position(|b| {
                b.selected_network
                    && b.location() == a.location()
                    && b.portfolio_group().as_ref() == Some(&group)
            })
            .unwrap_or(index)
    }

    pub fn remember_network(&mut self, index: usize) -> Result<()> {
        let account = self.accounts().get(index).ok_or("Unknown account")?;
        if account.portfolio_group().is_none() || account.selected_network {
            return Ok(());
        }
        let required = if account.network == "near" { 9 } else { 8 };
        let prior = self.preferred_network(index);
        let version = self.data.version;
        self.data.version = version.max(required);
        self.data.accounts[prior].selected_network = false;
        self.data.accounts[index].selected_network = true;
        if let Err(e) = self.save() {
            self.data.accounts[index].selected_network = false;
            self.data.accounts[prior].selected_network = prior != index;
            self.data.version = version;
            return Err(e);
        }
        Ok(())
    }

    pub fn account_entries(&self, index: usize) -> Result<Vec<usize>> {
        let account = self.accounts().get(index).ok_or("Unknown account")?;
        // NEAR rows represent distinct accounts. Only EVM networks share a deletion.
        if !account.chain().is_evm() {
            return Ok(vec![index]);
        }
        self.wallet_rows(account.location())
            .into_iter()
            .find(|row| row.contains(&index))
            .ok_or("Unknown account")
    }

    /// Each wallet links to its first account when one exists.
    pub fn wallets(&self) -> Vec<WalletEntry<'_>> {
        let mut entries = BTreeMap::new();
        for (i, a) in self.accounts().iter().enumerate() {
            entries.entry(a.location()).or_insert(Some(i));
        }
        for (g, w) in &self.data.wallets {
            entries.entry((g.as_str(), w.as_str())).or_insert(None);
        }
        let mut wallets = Vec::with_capacity(entries.len());
        for (g, w) in &self.data.menu.order {
            if let Some(((group, name), account)) = entries.remove_entry(&(g.as_str(), w.as_str()))
            {
                wallets.push(WalletEntry {
                    group,
                    name,
                    account,
                });
            }
        }
        wallets.extend(
            entries
                .into_iter()
                .map(|((group, name), account)| WalletEntry {
                    group,
                    name,
                    account,
                }),
        );
        wallets
    }

    pub fn startup_account(&self) -> usize {
        let index = self
            .data
            .menu
            .active
            .as_ref()
            .and_then(|(group, name)| {
                self.accounts()
                    .iter()
                    .position(|a| a.location() == (group, name))
            })
            .unwrap_or(0);
        self.preferred_network(index)
    }

    fn save_menu(&mut self, menu: WalletMenu) -> Result<()> {
        let prior = std::mem::replace(&mut self.data.menu, menu);
        let version = self.data.version;
        self.data.version = version.max(if self.data.menu.group_order.is_empty() {
            10
        } else {
            11
        });
        if let Err(e) = self.save() {
            self.data.menu = prior;
            self.data.version = version;
            return Err(e);
        }
        Ok(())
    }

    pub fn remember_wallet(&mut self, index: usize) -> Result<()> {
        let a = self.accounts().get(index).ok_or("Unknown account")?;
        let active = Some((a.group.clone(), a.wallet.clone()));
        if self.data.menu.active == active {
            return Ok(());
        }
        self.save_menu(WalletMenu {
            active,
            ..self.data.menu.clone()
        })
    }

    /// Reorder visible neighbors without moving accounts or changing wallet membership.
    pub fn move_wallet(&mut self, scope: Option<&str>, cursor: usize, down: bool) -> Result<usize> {
        let mut order = Vec::new();
        let mut visible = Vec::new();
        for wallet in self.wallets() {
            if scope.is_none_or(|g| g == wallet.group) {
                visible.push(order.len());
            }
            order.push((wallet.group.to_owned(), wallet.name.to_owned()));
        }
        let Some(next) = Self::neighbor(cursor, visible.len(), down) else {
            return Ok(cursor);
        };
        order.swap(visible[cursor], visible[next]);
        self.save_menu(WalletMenu {
            order,
            ..self.data.menu.clone()
        })?;
        Ok(next)
    }

    /// Move one step in group order and return the wallet's resulting group.
    pub fn step_wallet(&mut self, group: &str, name: &str, down: bool) -> Result<String> {
        let entries = self.wallets();
        let mut siblings = entries.iter().filter(|w| w.group == group);
        let index = siblings
            .position(|w| w.name == name)
            .ok_or("Unknown wallet")?;
        let within_group = if down {
            siblings.next().is_some()
        } else {
            index > 0
        };
        if within_group {
            self.move_wallet(Some(group), index, down)?;
            return Ok(group.into());
        }
        let groups = self.groups();
        let current = groups
            .iter()
            .position(|g| g.0 == group)
            .ok_or("Unknown group")?;
        let Some(next) = Self::neighbor(current, groups.len(), down) else {
            return Ok(group.into());
        };
        let dest = groups[next].0.to_owned();
        if entries.iter().any(|w| w.group == dest && w.name == name) {
            return Err("Wallet already exists in this group.");
        }

        let mut order: Vec<WalletId> = entries
            .iter()
            .filter(|w| (w.group, w.name) != (group, name))
            .map(|w| (w.group.into(), w.name.into()))
            .collect();
        let slot = if down {
            order.iter().position(|w| w.0 == dest)
        } else {
            order.iter().rposition(|w| w.0 == dest).map(|i| i + 1)
        };
        order.insert(slot.unwrap_or(order.len()), (dest.clone(), name.into()));
        self.relabel_wallet((group, name), (&dest, name), Some(order))?;
        Ok(dest)
    }

    fn neighbor(cursor: usize, len: usize, down: bool) -> Option<usize> {
        let next = if down {
            cursor.checked_add(1)?
        } else {
            cursor.checked_sub(1)?
        };
        (cursor < len && next < len).then_some(next)
    }

    pub fn move_group(&mut self, cursor: usize, down: bool) -> Result<usize> {
        let mut group_order: Vec<_> = self
            .groups()
            .into_iter()
            .map(|(g, _)| g.to_owned())
            .collect();
        let Some(next) = Self::neighbor(cursor, group_order.len(), down) else {
            return Ok(cursor);
        };
        group_order.swap(cursor, next);
        self.save_menu(WalletMenu {
            group_order,
            ..self.data.menu.clone()
        })?;
        Ok(next)
    }

    /// The optional index points into wallets(), including empty wallets.
    pub fn groups(&self) -> Vec<(&str, Option<usize>)> {
        let mut groups: BTreeMap<&str, Option<usize>> = self
            .data
            .groups
            .iter()
            .map(|g| (g.as_str(), None))
            .collect();
        for (i, w) in self.wallets().iter().enumerate() {
            groups.entry(w.group).or_default().get_or_insert(i);
        }
        let mut ordered = Vec::with_capacity(groups.len());
        for name in &self.data.menu.group_order {
            if let Some(entry) = groups.remove_entry(name.as_str()) {
                ordered.push(entry);
            }
        }
        ordered.extend(groups);
        ordered
    }

    fn has_group(&self, name: &str) -> bool {
        self.data.groups.contains(name) || self.wallets().iter().any(|w| w.group == name)
    }

    fn save_labels(
        &mut self,
        groups: BTreeSet<String>,
        wallets: BTreeSet<(String, String)>,
    ) -> Result<()> {
        let previous_groups = std::mem::replace(&mut self.data.groups, groups);
        let previous_wallets = std::mem::replace(&mut self.data.wallets, wallets);
        let version = self.data.version;
        self.data.version = version.max(if self.data.wallets.is_empty() { 4 } else { 5 });
        if let Err(e) = self.save() {
            self.data.groups = previous_groups;
            self.data.wallets = previous_wallets;
            self.data.version = version;
            return Err(e);
        }
        Ok(())
    }

    pub fn add_wallet(&mut self, group: &str, name: &str) -> Result<()> {
        if !valid_name(group) || !valid_name(name) {
            return Err("Invalid group or wallet name");
        }
        if self
            .wallets()
            .iter()
            .any(|w| w.group == group && w.name == name)
        {
            return Err("Wallet already exists in this group.");
        }
        let mut wallets = self.data.wallets.clone();
        wallets.insert((group.into(), name.into()));
        self.save_labels(self.data.groups.clone(), wallets)
    }

    pub fn delete_wallet(&mut self, group: &str, name: &str) -> Result<()> {
        if self
            .accounts()
            .iter()
            .any(|a| a.location() == (group, name))
        {
            return Err("Only empty wallets can be deleted.");
        }
        let mut wallets = self.data.wallets.clone();
        if !wallets.remove(&(group.into(), name.into())) {
            return Err("Unknown wallet");
        }
        let mut groups = self.data.groups.clone();
        groups.insert(group.into());
        let menu = self.data.menu.clone();
        self.data
            .menu
            .order
            .retain(|(g, w)| g != group || w != name);
        if self
            .data
            .menu
            .active
            .as_ref()
            .is_some_and(|(g, w)| g == group && w == name)
        {
            self.data.menu.active = None;
        }
        let prior = self.data.seeds.clone();
        self.data.seeds.retain(|s| s.location() != (group, name));
        if let Err(e) = self.save_labels(groups, wallets) {
            self.data.menu = menu;
            self.data.seeds = prior;
            return Err(e);
        }
        Ok(())
    }

    pub fn rename_wallet(&mut self, group: &str, old: &str, new: &str) -> Result<()> {
        if !valid_name(new) {
            return Err("Invalid wallet name. Use 1–18 characters without spaces at the ends.");
        }
        let entries = self.wallets();
        if !entries.iter().any(|w| w.group == group && w.name == old) {
            return Err("Unknown wallet");
        }
        if old == new {
            return Ok(());
        }
        if entries.iter().any(|w| w.group == group && w.name == new) {
            return Err("Wallet already exists in this group.");
        }
        self.relabel_wallet((group, old), (group, new), None)
    }

    // Both keys are validated by the caller. Keep account indices and vault IDs stable.
    fn relabel_wallet(
        &mut self,
        old: (&str, &str),
        new: (&str, &str),
        order: Option<Vec<WalletId>>,
    ) -> Result<()> {
        let mut groups = self.data.groups.clone();
        let mut wallets = self.data.wallets.clone();
        wallets.remove(&(old.0.into(), old.1.into()));
        wallets.insert((new.0.into(), new.1.into()));
        let menu = self.data.menu.clone();
        let version = self.data.version;
        for (g, w) in self.data.menu.labels() {
            if (g.as_str(), w.as_str()) == old {
                *g = new.0.into();
                *w = new.1.into();
            }
        }
        if let Some(order) = order {
            groups.insert(old.0.into());
            self.data.menu.order = order;
            self.data.version = version.max(10);
        }
        self.relabel_records(old, new);
        if let Err(e) = self.save_labels(groups, wallets) {
            self.data.menu = menu;
            self.data.version = version;
            self.relabel_records(new, old);
            return Err(e);
        }
        Ok(())
    }

    fn relabel_records(&mut self, old: (&str, &str), new: (&str, &str)) {
        for a in &mut self.data.accounts {
            if a.location() == old {
                a.group = new.0.into();
                a.wallet = new.1.into();
            }
        }
        for s in &mut self.data.seeds {
            if s.location() == old {
                s.group = new.0.into();
                s.wallet = new.1.into();
            }
        }
    }

    pub fn add_group(&mut self, name: &str) -> Result<()> {
        if !valid_name(name) {
            return Err("Invalid group name. Use 1–18 characters without spaces at the ends.");
        }
        if self.has_group(name) {
            return Err("Group already exists. Choose another name.");
        }
        let mut groups = self.data.groups.clone();
        groups.insert(name.into());
        self.save_labels(groups, self.data.wallets.clone())
    }

    pub fn delete_group(&mut self, name: &str) -> Result<()> {
        if self.wallets().iter().any(|w| w.group == name) {
            return Err("Only empty groups can be deleted.");
        }
        let mut groups = self.data.groups.clone();
        if !groups.remove(name) {
            return Err("Unknown group");
        }
        let prior = self.data.menu.group_order.clone();
        self.data.menu.group_order.retain(|g| g != name);
        if let Err(e) = self.save_labels(groups, self.data.wallets.clone()) {
            self.data.menu.group_order = prior;
            return Err(e);
        }
        Ok(())
    }

    pub fn rename_group(&mut self, old: &str, new: &str) -> Result<()> {
        if !valid_name(new) {
            return Err("Invalid group name. Use 1–18 characters without spaces at the ends.");
        }
        if !self.has_group(old) {
            return Err("Unknown group");
        }
        if old == new {
            return Ok(());
        }
        if self.has_group(new) {
            return Err("Group already exists. Choose another name.");
        }
        let mut groups = self.data.groups.clone();
        groups.remove(old);
        groups.insert(new.into());
        for a in &mut self.data.accounts {
            if a.group == old {
                a.group = new.into();
            }
        }
        let wallets = self
            .data
            .wallets
            .iter()
            .map(|(g, w)| (if g == old { new.into() } else { g.clone() }, w.clone()))
            .collect();
        let menu = self.data.menu.clone();
        for g in &mut self.data.menu.group_order {
            if g == old {
                *g = new.into();
            }
        }
        for (g, _) in self.data.menu.labels() {
            if g == old {
                *g = new.into();
            }
        }
        let prior = self.data.seeds.clone();
        for s in &mut self.data.seeds {
            if s.group == old {
                s.group = new.into()
            }
        }
        if let Err(error) = self.save_labels(groups, wallets) {
            self.data.menu = menu;
            self.data.seeds = prior;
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
        let mut entries = self.account_entries(index)?;
        entries.sort_unstable();
        let mut removed = Vec::with_capacity(entries.len());
        for i in entries.into_iter().rev() {
            removed.push((i, self.data.accounts.remove(i)));
        }
        let mut wallets = self.data.wallets.clone();
        let (group, wallet) = removed[0].1.location();
        wallets.insert((group.into(), wallet.into()));
        if let Err(error) = self.save_labels(self.data.groups.clone(), wallets) {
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
        if self.is_seed_wallet((group, wallet)) {
            return Err("Use the interactive terminal to derive this wallet’s address.");
        }
        self.insert_account(n, address, group, wallet, None)
    }

    fn insert_account(
        &mut self,
        n: &Network,
        address: String,
        group: &str,
        wallet: &str,
        origin: Option<vault::Origin>,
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
            .any(|a| a.tracks_address(n, &address))
        {
            return Err("Already watching this address on this network");
        }
        self.data.accounts.push(Account {
            group: group.into(),
            wallet: wallet.into(),
            origin,
            stake: Default::default(),
            tokens: vec![],
            tokens_collapsed: false,
            hyper_missing: 0,
            selected_network: false,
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

    /// Import already checked balances. Queue one address-free request per market.
    pub fn price_targets(&self, location: (&str, &str)) -> Vec<Target> {
        let mut seen = BTreeSet::new();
        self.accounts()
            .iter()
            .filter(|a| a.location() == location)
            .filter_map(|a| {
                let n = a.chain();
                let market = n.market_id();
                seen.insert(market).then(|| Target {
                    slug: n.slug,
                    scope: Scope::Prices {
                        group: a.group.clone(),
                        wallet: a.wallet.clone(),
                        market,
                    },
                })
            })
            .collect()
    }

    pub fn apply(&mut self, target: &Target, readings: Readings) -> Result<Vec<&'static str>> {
        if let Scope::Token { id, .. } = &target.scope {
            return self.apply_token(target, id, readings);
        }
        let mut accounts = self.data.accounts.iter_mut().filter(|a| target.matches(a));
        let first = accounts.next().ok_or("Unknown account")?;
        let mut errors = vec![];
        let mut changed = false;
        if let Some(hyper) = readings.hyper {
            if first.network != "hypercore" {
                return Err("Unexpected Hyperliquid balances");
            }
            if first.apply_hyper(hyper, &mut errors) {
                self.data.version = self.data.version.max(16);
                changed = true;
            }
        }
        if let Some(result) = readings.stake {
            first.stake.status = Some(result.is_ok());
            match result {
                Ok(amount) => {
                    if amount.0 != 0 || first.stake.balance.is_some() {
                        first.stake.balance = (amount.0 != 0).then(|| Snapshot::new(amount.0));
                        self.data.version = self.data.version.max(14);
                        changed = true;
                    }
                }
                Err(e) => errors.extend(["Staking update failed", e]),
            }
        }
        if let Some(balance) = readings.balance {
            match first.balance_status.record(balance) {
                Ok(v) => {
                    first.balance = Some(Snapshot::new(v.0));
                    changed = true;
                }
                Err(e) => errors.extend(["Balance update failed", e]),
            }
        }
        let mut status = LookupStatus::default();
        let price = status.record(readings.price);
        if let Err(e) = price {
            errors.extend(["USD price update failed", e]);
        }
        for account in std::iter::once(first).chain(accounts) {
            account.price_status = status;
            account.previous = None;
            if let Ok((v, time)) = &price {
                account.previous = readings.previous.as_ref().map(|q| Quote(q.0));
                account.price = Some(Snapshot {
                    value: v.0.to_string(),
                    time: *time,
                });
                changed = true;
            }
        }
        if changed {
            self.data.version = self.data.version.max(7);
            self.save()?;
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
                stake: None,
                hyper: None,
                token_balance: None,
                balance: Some(balance(a.chain(), a.address())),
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
    fn empty_groups_survive_migration_and_failed_edits() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import(near, "sample-fixture.near".into()).unwrap();
        assert_eq!(p.data.version, 2);
        assert!(p.delete_group(MAIN).is_err());
        assert!(p.add_group(MAIN).is_err());
        assert!(p.add_group(" ").is_err());
        p.add_group("Work").unwrap();
        assert!(p.rename_group(MAIN, "Work").is_err());
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.data.version, 4);
        assert_eq!(p.groups(), [(MAIN, Some(0)), ("Work", None)]);
        let path = p.path.clone();
        p.path = dir.path().join("missing/watch.json");
        assert_eq!(p.delete_group("Work"), Err(SAVE));
        assert_eq!(p.add_group("Other"), Err(SAVE));
        assert_eq!(p.rename_group("Work", "Other"), Err(SAVE));
        assert_eq!(p.groups(), [(MAIN, Some(0)), ("Work", None)]);
        p.path = path;
        p.delete_account(0).unwrap();
        p.delete_group("Work").unwrap();
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.groups(), [(MAIN, Some(0))]);
        assert!(p.wallets()[0].account.is_none());
    }

    #[test]
    fn wallets_migrate_without_merging_or_orphaning_groups() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import(near, "wallet-a.near".into()).unwrap();
        p.import(near, "wallet-b.near".into()).unwrap();
        p.add_group("Other").unwrap();
        assert_eq!(p.data.version, 4);
        assert!(p.delete_wallet(MAIN, WATCH_ONLY).is_err());
        assert!(p.add_wallet(MAIN, WATCH_ONLY).is_err());
        p.add_wallet("Other", WATCH_ONLY).unwrap();
        assert!(p.delete_group("Other").is_err());
        p.add_wallet(MAIN, "Spare").unwrap();
        assert!(p.rename_wallet(MAIN, WATCH_ONLY, "Spare").is_err());
        assert!(p.rename_wallet(MAIN, WATCH_ONLY, "").is_err());
        let path = p.path.clone();
        p.path = dir.path().join("missing/watch.json");
        assert_eq!(p.rename_wallet(MAIN, WATCH_ONLY, "Test"), Err(SAVE));
        assert_eq!(p.delete_wallet(MAIN, "Spare"), Err(SAVE));
        assert_eq!(p.add_wallet(MAIN, "Lost"), Err(SAVE));
        assert_eq!(p.wallets().len(), 3);
        assert!(
            p.accounts()
                .iter()
                .all(|a| a.location() == (MAIN, WATCH_ONLY))
        );
        p.path = path;
        p.rename_wallet(MAIN, WATCH_ONLY, "Test").unwrap();
        p.rename_group("Other", "Travel").unwrap();
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.data.version, 5);
        assert!(p.accounts().iter().all(|a| a.location() == (MAIN, "Test")));
        assert_eq!(p.wallets().len(), 3);
        p.delete_wallet("Travel", WATCH_ONLY).unwrap();
        p.delete_group("Travel").unwrap();
        p.delete_account(0).unwrap();
        assert!(p.delete_wallet(MAIN, "Test").is_err());
        p.delete_account(0).unwrap();
        p.delete_wallet(MAIN, "Test").unwrap();
        assert_eq!(p.wallets()[0].name, "Spare");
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
    fn usd_sort_combines_evm_before_rounding_and_deletes_by_storage_index() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let address = format!("0x{}", "12".repeat(20));
        for (slug, id, mills) in [
            ("near", "unknown.near".to_string(), None),
            ("near", "first.near".into(), Some(5)),
            ("eth", address.clone(), Some(2)),
            ("near", "second.near".into(), Some(5)),
            ("base", address, Some(4)),
            ("near", "zero.near".into(), Some(0)),
        ] {
            let n = NETWORKS.iter().find(|n| n.slug == slug).unwrap();
            let i = p.import(n, id).unwrap();
            if let Some(mills) = mills {
                let amount = mills * 10u128.pow(u32::from(n.decimals) - 3);
                p.refresh_with(
                    i,
                    |_, _| primary(Ok(AtomicAmount(amount))),
                    |_| primary(Ok((Quote(1_000_000_000_000), 123))),
                )
                .unwrap();
            }
        }
        assert_eq!(
            p.wallet_rows((MAIN, WATCH_ONLY)),
            vec![vec![1, 3, 5, 0], vec![4, 2]]
        );
        p.delete_account(4).unwrap();
        assert!(p.accounts().iter().all(|a| a.network == "near"));
    }

    #[test]
    fn group_order_preserves_wallet_menu_and_rolls_back_failed_writes() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import_into(near, "sample.near".into(), MAIN, "First")
            .unwrap();
        p.add_group("Empty").unwrap();
        p.add_wallet("Work", "Second").unwrap();
        p.move_wallet(None, 1, false).unwrap();
        p.remember_wallet(0).unwrap();
        assert_eq!(p.data.version, 10);
        p.move_group(2, false).unwrap();
        assert_eq!(p.data.version, 11);
        p.rename_group("Work", "Away").unwrap();
        let path = p.path.clone();
        p.path = dir.path().join("missing/watch.json");
        assert_eq!(p.move_group(1, true), Err(SAVE));
        assert_eq!(p.delete_group("Empty"), Err(SAVE));
        assert_eq!(p.rename_group("Away", "Travel"), Err(SAVE));
        assert_eq!(
            p.groups(),
            [("Empty", None), ("Away", Some(0)), (MAIN, Some(1))]
        );
        p.path = path;
        p.delete_group("Empty").unwrap();
        p.move_wallet(None, 0, true).unwrap();
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.groups(), [("Away", Some(1)), (MAIN, Some(0))]);
        assert_eq!(p.wallets()[0].name, "First");
        assert_eq!(
            p.accounts()[p.startup_account()].location(),
            (MAIN, "First")
        );
    }

    #[test]
    fn cross_group_move_is_atomic_and_preserves_seed_and_active_wallet() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("watch.json"),br#"{"version":6,"seeds":[{"group":"A","wallet":"Seed","salt":[0,0,0,0,0,0,0,0,0,0,0,0,0,0,0,0]}],"accounts":[{"group":"B","wallet":"Other","network":"near","address":"other.near"},{"group":"A","wallet":"Seed","network":"near","address":"first.near"},{"group":"A","wallet":"Seed","network":"near","address":"second.near"}]}"#).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let path = p.path.clone();
        p.path = dir.path().join("missing/watch.json");
        assert_eq!(p.step_wallet("A", "Seed", true), Err(SAVE));
        assert_eq!(p.data.version, 6);
        assert!(p.data.menu.empty() && p.data.groups.is_empty());
        assert!(p.is_seed_wallet(("A", "Seed")));
        assert_eq!(p.accounts()[2].location(), ("A", "Seed"));
        p.path = path;
        p.remember_wallet(1).unwrap();
        p.step_wallet("A", "Seed", true).unwrap();
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.groups(), [("A", None), ("B", Some(0))]);
        assert_eq!(p.wallets()[0].name, "Seed");
        assert_eq!(p.startup_account(), 1);
        assert!(p.is_seed_wallet(("B", "Seed")));
        assert_eq!(p.accounts()[2].location(), ("B", "Seed"));
        p.add_wallet("A", "First").unwrap();
        p.step_wallet("B", "Seed", false).unwrap();
        let rows = p.wallets();
        assert_eq!(
            rows.iter()
                .filter(|w| w.group == "A")
                .map(|w| w.name)
                .collect::<Vec<_>>(),
            ["First", "Seed"]
        );
        assert!(p.is_seed_wallet(("A", "Seed")));
    }

    #[test]
    fn menu_migration_rename_filtered_move_and_rollback() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import_into(near, "a.near".into(), MAIN, "A").unwrap();
        p.import_into(near, "b.near".into(), MAIN, "B").unwrap();
        p.add_wallet("Travel", "C").unwrap();
        assert_eq!(p.data.version, 5);
        p.remember_wallet(1).unwrap();
        assert_eq!(p.data.version, 10);
        p.move_wallet(None, 2, false).unwrap();
        p.move_wallet(Some(MAIN), 1, false).unwrap();
        p.rename_wallet(MAIN, "B", "Z").unwrap();
        p.rename_group(MAIN, "Savings").unwrap();
        let names = |p: &Profile| {
            p.wallets()
                .iter()
                .map(|w| w.name.to_owned())
                .collect::<Vec<_>>()
        };
        assert_eq!(names(&p), ["Z", "C", "A"]);
        let path = p.path.clone();
        p.path = dir.path().join("missing/watch.json");
        assert_eq!(p.move_wallet(None, 0, true), Err(SAVE));
        assert_eq!(p.remember_wallet(0), Err(SAVE));
        assert_eq!(p.rename_wallet("Savings", "Z", "Q"), Err(SAVE));
        assert_eq!(p.delete_wallet("Travel", "C"), Err(SAVE));
        assert_eq!(names(&p), ["Z", "C", "A"]);
        assert_eq!(p.startup_account(), 1);
        p.path = path;
        p.delete_wallet("Travel", "C").unwrap();
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(names(&p), ["Z", "A"]);
        assert_eq!(
            p.accounts()[p.startup_account()].location(),
            ("Savings", "Z")
        );
    }

    #[test]
    fn network_preference_survives_usd_sort_migration_and_failed_edits() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        for slug in ["eth", "base"] {
            let n = NETWORKS.iter().find(|n| n.slug == slug).unwrap();
            p.import(n, format!("0x{}", "ab".repeat(20))).unwrap();
        }
        let price = |_: &Network| primary(Ok((Quote(1_000_000_000_000), 123)));
        p.refresh_with(0, |_, _| primary(Ok(AtomicAmount(1))), price)
            .unwrap();
        assert_eq!(p.data.version, 7);
        p.remember_network(1).unwrap();
        p.refresh_with(1, |_, _| primary(Ok(AtomicAmount(2))), price)
            .unwrap();
        assert_eq!(p.wallet_rows((MAIN, WATCH_ONLY))[0], [1, 0]);
        assert_eq!(p.preferred_network(0), 1);
        p.path = dir.path().join("missing/watch.json");
        assert_eq!(p.remember_network(0), Err(SAVE));
        assert_eq!(p.preferred_network(0), 1);
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.data.version, 8);
        assert_eq!(p.preferred_network(0), 1);
        assert!(p.accounts()[1].cached());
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
    fn cache_survives_partial_failure_and_reopen() {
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
        assert_eq!(p.accounts()[0].value().as_deref(), Some("4.50"));
        assert!(p.accounts()[i].cached_balance() && p.accounts()[i].cached_price());
        p.refresh_with(
            i,
            |_, _| primary(Ok(AtomicAmount(0))),
            |_| primary(Err("timeout")),
        )
        .unwrap();
        assert!(p.accounts()[0].cached_price() && !p.accounts()[0].cached_balance());
        assert_eq!(p.accounts()[0].price().unwrap().1, 456);
        assert_eq!(p.accounts()[0].value().as_deref(), Some("0.00"));
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.accounts()[0].balance.as_ref().unwrap().number(), 0);
        assert!(p.accounts()[0].cached_balance());
    }

    #[test]
    fn failed_cache_write_preserves_prior_readings_on_disk() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let near = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        let i = p.import(near, "sample.near".into()).unwrap();
        let refresh = |p: &mut Profile, amount| {
            p.refresh_with(
                i,
                |_, _| primary(Ok(AtomicAmount(amount))),
                |_| primary(Ok((Quote(1_000_000_000_000), 123))),
            )
        };
        refresh(&mut p, 4).unwrap();
        p.path = dir.path().join("missing/watch.json");
        assert_eq!(refresh(&mut p, 5), Err(SAVE));
        drop(p);
        let p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.accounts()[i].balance.as_ref().unwrap().number(), 4);
        assert!(p.accounts()[i].cached());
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
            stake: None,
            hyper: None,
            token_balance: None,
            price: primary(Ok((Quote(90_000_000_000_000), 100_000))),
            balance: Some(primary(Ok(AtomicAmount(2 * 10u128.pow(24))))),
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
        assert!(
            saved.contains("balance") && saved.contains("price") && !saved.contains("previous")
        );
        p.apply(&target, readings(None)).unwrap();
        assert!(p.wallet_summary((MAIN, WATCH_ONLY)).2.is_none());
        assert!(p.accounts()[0].change().is_none());
        assert_eq!(p.accounts()[0].unit_price().as_deref(), Some("$90.00"));
        p.delete_account(0).unwrap();
        assert!(p.apply(&target, readings(None)).is_err());
        assert!(p.accounts()[0].price().is_none());
    }
}
