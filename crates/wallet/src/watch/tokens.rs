//! Token identity is scoped to one saved network and owner.
use super::*;
use mnyawa_chains::{
    BigUint,
    token::{TokenReadings, valid_symbol},
};

type Holding = (BigUint, u8, Quote);
type Entry = (Option<Holding>, Option<Quote>);

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Token {
    id: String,
    symbol: String,
    decimals: u8,
    balance: Snapshot,
    price: Option<Snapshot>,
    #[serde(skip)]
    previous: Option<Quote>,
    #[serde(skip)]
    pub balance_status: LookupStatus,
    #[serde(skip)]
    pub price_status: LookupStatus,
}

impl Token {
    pub fn id(&self) -> &str {
        &self.id
    }
    pub fn symbol(&self) -> &str {
        &self.symbol
    }
    pub fn decimals(&self) -> u8 {
        self.decimals
    }
    pub fn balance(&self) -> (String, u64) {
        let mut value = self.balance.value.clone();
        let d = usize::from(self.decimals);
        if d > 0 {
            if value.len() <= d {
                value = format!("{value:0>width$}", width = d + 1);
            }
            value.insert(value.len() - d, '.');
        }
        (value, self.balance.time)
    }
    pub fn price(&self) -> Option<(String, u64)> {
        self.price
            .as_ref()
            .map(|p| (Quote(p.number()).unit_price(), p.time))
    }
    pub fn cached_balance(&self) -> bool {
        self.balance_status.success() != Some(true)
    }
    pub fn cached_price(&self) -> bool {
        self.price.is_some() && self.price_status.success() != Some(true)
    }
    fn holding(&self) -> Option<Holding> {
        Some((
            self.balance.value.parse().ok()?,
            self.decimals,
            Quote(self.price.as_ref()?.number()),
        ))
    }
    pub fn usd_balance(&self) -> Option<String> {
        let (amount, d, q) = self.holding()?;
        Some(mnyawa_chains::usd_balance(amount, d, &q))
    }
    pub fn change(&self) -> Option<MarketChange> {
        let (amount, d, now) = self.holding()?;
        let previous = Quote(self.previous.as_ref()?.0);
        if amount == BigUint::default() {
            let mut change = MarketChange::price(now, previous)?;
            change.usd = Some("$0.00".into());
            return Some(change);
        }
        MarketChange::holdings(std::iter::once((amount, d, now, previous)))
    }
}

pub struct Preview {
    network: &'static str,
    owner: String,
    token: Token,
}

impl Preview {
    pub fn token(&self) -> &Token {
        &self.token
    }
    fn new(
        network: &'static str,
        owner: String,
        id: String,
        reading: TokenReadings,
    ) -> Result<Self> {
        let mut balance_status = LookupStatus::default();
        let balance = balance_status.record(reading.balance)?;
        let mut price_status = LookupStatus::default();
        let price = price_status
            .record(Lookup {
                result: reading.price,
                used_backup: false,
            })
            .ok()
            .map(|(q, time)| Snapshot {
                value: q.0.to_string(),
                time,
            });
        Ok(Self {
            network,
            owner,
            token: Token {
                id,
                symbol: balance.symbol.or(reading.symbol).unwrap_or_default(),
                decimals: balance.decimals,
                balance: snapshot(balance.units),
                price,
                previous: reading.previous,
                balance_status,
                price_status,
            },
        })
    }
}

fn snapshot(units: BigUint) -> Snapshot {
    Snapshot {
        value: units.to_string(),
        time: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    }
}

impl Account {
    pub fn tokens(&self) -> &[Token] {
        &self.tokens
    }
    pub fn token_targets(&self) -> impl Iterator<Item = Target> {
        self.tokens.iter().map(|t| Target {
            slug: self.chain().slug,
            scope: Scope::Token {
                owner: self.address.clone(),
                id: t.id.clone(),
            },
        })
    }
    pub(super) fn holdings(&self) -> impl Iterator<Item = Entry> + Clone {
        std::iter::once_with(|| {
            (
                self.holding().map(|(amount, d, q)| (amount.0.into(), d, q)),
                self.previous.as_ref().map(|v| Quote(v.0)),
            )
        })
        .chain(
            std::iter::once_with(|| {
                let holding = self
                    .stake
                    .balance
                    .as_ref()
                    .zip(self.price.as_ref())
                    .map(|(v, p)| (v.number().into(), self.chain().decimals, Quote(p.number())));
                (holding, self.previous.as_ref().map(|v| Quote(v.0)))
            })
            .take(usize::from(
                self.show_stake() && !self.stake_zero() && !self.chain().stake_in_balance(),
            )),
        )
        .chain(
            self.tokens
                .iter()
                .map(|t| (t.holding(), t.previous.as_ref().map(|v| Quote(v.0)))),
        )
    }
    pub(super) fn validate_tokens(
        &self,
        version: u8,
        valid_time: impl Fn(&Snapshot) -> bool,
    ) -> Result<()> {
        let near = self.network == "near";
        let bits = match self.network.as_str() {
            "near" => 128,
            "sol" => 64,
            _ => 256,
        };
        let mut ids = BTreeSet::new();
        for t in &self.tokens {
            let raw = &t.balance.value;
            if version < 13
                || (near && version < 15)
                || self.chain().token_id(&t.id).as_deref() != Ok(t.id.as_str())
                || !ids.insert(&t.id)
                || !valid_symbol(&t.symbol)
                || !valid_time(&t.balance)
                || raw.len() > 78
                || !raw
                    .parse::<BigUint>()
                    .is_ok_and(|a| a.bits() <= bits && a.to_string() == *raw)
                || t.price.as_ref().is_some_and(|s| {
                    !valid_time(s)
                        || !s
                            .value
                            .parse::<u128>()
                            .is_ok_and(|n| n > 0 && n.to_string() == s.value)
                })
            {
                return Err(INVALID);
            }
        }
        Ok(())
    }
    fn new_token_id(&self, input: &str) -> Result<String> {
        let id = self.chain().token_id(input)?;
        if self.tokens.iter().any(|t| t.id == id) {
            return Err("Token already saved on this account");
        }
        Ok(id)
    }
    pub fn preview_token(
        &self,
        input: &str,
    ) -> Result<impl FnOnce() -> Result<Preview> + Send + 'static> {
        let id = self.new_token_id(input)?;
        let network = self.chain();
        let owner = self.address.clone();
        Ok(move || {
            let reading = Client::new()?.token(network, &owner, &id, true)?;
            Preview::new(network.slug, owner, id, reading)
        })
    }
}

impl Profile {
    pub fn save_token(&mut self, index: usize, mut preview: Preview, label: &str) -> Result<usize> {
        let a = self.data.accounts.get_mut(index).ok_or("Unknown account")?;
        if a.address != preview.owner || a.network != preview.network {
            return Err("Account changed");
        }
        a.new_token_id(&preview.token.id)?;
        if preview.token.symbol.is_empty() {
            preview.token.symbol = label.into();
        }
        if !valid_symbol(&preview.token.symbol) {
            return Err("Invalid token symbol");
        }
        let pos = a.tokens.len();
        a.tokens.push(preview.token);
        let old = self.data.version;
        self.data.version = self
            .data
            .version
            .max(if a.network == "near" { 15 } else { 13 });
        if let Err(e) = self.save() {
            self.data.version = old;
            self.data.accounts[index].tokens.pop();
            return Err(e);
        }
        Ok(pos)
    }

    pub fn remove_token(&mut self, index: usize, pos: usize) -> Result<()> {
        let a = self.data.accounts.get_mut(index).ok_or("Unknown account")?;
        if pos >= a.tokens.len() {
            return Err("Unknown token");
        }
        let token = a.tokens.remove(pos);
        if let Err(e) = self.save() {
            self.data.accounts[index].tokens.insert(pos, token);
            return Err(e);
        }
        Ok(())
    }

    pub(super) fn apply_token(
        &mut self,
        target: &Target,
        id: &str,
        readings: Readings,
    ) -> Result<Vec<&'static str>> {
        let t = self
            .data
            .accounts
            .iter_mut()
            .find(|a| target.matches(a))
            .and_then(|a| a.tokens.iter_mut().find(|t| t.id == id))
            .ok_or("Unknown token")?;
        let mut errors = vec![];
        let balance = readings.token_balance.ok_or("Missing token lookup")?;
        let mut changed = false;
        match t.balance_status.record(balance) {
            Ok(b) if b.decimals == t.decimals => {
                t.balance = snapshot(b.units);
                changed = true;
            }
            Ok(_) => {
                t.balance_status = LookupStatus {
                    primary: Some(false),
                    backup: None,
                };
                return Ok(vec!["Token decimals changed"]);
            }
            Err(e) => errors.push(e),
        }
        t.previous = None;
        match t.price_status.record(readings.price) {
            Ok((q, time)) => {
                t.price = Some(Snapshot {
                    value: q.0.to_string(),
                    time,
                });
                t.previous = readings.previous;
                changed = true;
            }
            Err(e) => errors.push(e),
        }
        if changed {
            self.save()?;
        }
        Ok(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mnyawa_chains::token::TokenBalance;
    const USD: u128 = 1_000_000_000_000;

    fn preview(a: &Account, id: &str, units: BigUint) -> Preview {
        Preview::new(
            a.chain().slug,
            a.address().into(),
            id.into(),
            TokenReadings {
                balance: Lookup {
                    result: Ok(TokenBalance {
                        units,
                        decimals: 6,
                        symbol: None,
                    }),
                    used_backup: false,
                },
                price: Ok((Quote(USD), 123)),
                previous: Some(Quote(USD / 2)),
                symbol: None,
            },
        )
        .unwrap()
    }

    #[test]
    fn token_near_migrates_staked_account_and_preserves_u128() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("watch.json");
        fs::write(&path,br#"{"version":14,"accounts":[{"group":"Main","wallet":"Test","network":"near","address":"fixture.near","stake":{"balance":{"value":"1","time":1}}}]}"#).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let mut token = preview(&p.accounts()[0], "fixture.ft.near", u128::MAX.into());
        token.token.decimals = 24;
        p.save_token(0, token, "TEST").unwrap();
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.data.version, 15);
        let a = &p.accounts()[0];
        assert_eq!(
            a.tokens()[0].balance().0,
            "340282366920938.463463374607431768211455"
        );
        assert!(a.preview_token("fixture.ft.near").is_err());
        assert!(a.show_stake());
        assert!(a.token_targets().next().unwrap().matches(a));
        p.remove_token(0, 0).unwrap();
        assert!(p.accounts()[0].show_stake());
        assert!(p.accounts()[0].tokens().is_empty());
    }

    #[test]
    fn token_migration_cache_rollback_and_parent_deletion() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let owner = format!("0x{}", "ab".repeat(20));
        let id = format!("0x{}", "cd".repeat(20));
        p.data.version = 12;
        for slug in ["eth", "base"] {
            p.import(
                NETWORKS.iter().find(|n| n.slug == slug).unwrap(),
                owner.clone(),
            )
            .unwrap();
        }
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.data.version, 12);
        let add = |p: &mut Profile, i| {
            p.save_token(
                i,
                preview(&p.accounts()[i], &id, 56_000_000u64.into()),
                "USDC",
            )
        };
        let path = p.path.clone();
        p.path = dir.path().join("missing/watch.json");
        assert!(add(&mut p, 0).is_err());
        assert_eq!(p.data.version, 12);
        assert!(p.accounts()[0].tokens.is_empty());
        p.path = path.clone();
        add(&mut p, 1).unwrap();
        assert_eq!(p.wallet_rows((MAIN, WATCH_ONLY)), [vec![1, 0]]);
        assert!(add(&mut p, 1).is_err());
        assert!(
            p.accounts()[1]
                .preview_token(&format!("0x{}", "CD".repeat(20)))
                .is_err()
        );
        add(&mut p, 0).unwrap();
        assert_eq!(p.portfolio_usd(), (Some("$112.00".into()), 2));
        for a in &mut p.data.accounts {
            a.balance = Some(Snapshot::new(0));
            a.price = Some(Snapshot::new(USD));
        }
        let (value, missing, change) = p.wallet_summary((MAIN, WATCH_ONLY));
        assert_eq!((value, missing), (Some("$112.00".into()), 0));
        assert_eq!(change.unwrap().usd.as_deref(), Some("+$56.00"));
        p.path = dir.path().join("missing/watch.json");
        assert!(p.remove_token(0, 0).is_err());
        assert_eq!(p.accounts()[0].tokens.len(), 1);
        p.path = path;
        p.remove_token(0, 0).unwrap();
        let max = (BigUint::from(1u8) << 256usize) - 1u8;
        let v = preview(&p.accounts()[0], &id, max.clone());
        p.save_token(0, v, "BIG").unwrap();
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.data.version, 13);
        assert_eq!(
            p.accounts()[0].tokens[0].balance().0.replace('.', ""),
            max.to_string()
        );
        let target = p.accounts()[1].token_targets().next().unwrap();
        let failed = || Readings {
            balance: None,
            stake: None,
            token_balance: Some(Lookup {
                result: Err("offline"),
                used_backup: true,
            }),
            price: Lookup {
                result: Err("offline"),
                used_backup: false,
            },
            previous: None,
        };
        assert_eq!(p.apply(&target, failed()).unwrap().len(), 2);
        let t = &p.accounts()[1].tokens[0];
        assert_eq!(t.balance().0, "56.000000");
        assert!(t.cached_price() && t.cached_balance());
        assert_eq!(t.usd_balance().as_deref(), Some("$56.00"));
        p.remove_token(1, 0).unwrap();
        assert!(p.apply(&target, failed()).is_err());
        p.delete_account(0).unwrap();
        drop(p);
        assert!(Profile::open(dir.path()).unwrap().accounts().is_empty());
    }
}
