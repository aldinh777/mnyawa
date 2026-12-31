use super::*;

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stake {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) balance: Option<Snapshot>,
    #[serde(skip)]
    pub(super) status: Option<bool>,
}
impl Stake {
    pub(super) fn empty(&self) -> bool {
        self.id.is_empty() && self.balance.is_none()
    }
}

impl Account {
    pub(super) fn tracks_address(&self, n: &Network, address: &str) -> bool {
        self.network == n.slug
            && (n.same_address(&self.address, address)
                || (n.slug == "icp" && n.same_address(self.stake_id(), address)))
    }
    pub fn stake_id(&self) -> &str {
        &self.stake.id
    }
    pub fn staked(&self) -> Option<(String, u64)> {
        let v = self.stake.balance.as_ref()?;
        Some((
            AtomicAmount(v.number()).display_units(self.chain().decimals),
            v.time,
        ))
    }
    pub fn stake_status(&self) -> Option<bool> {
        self.stake.status
    }
    pub fn stake_zero(&self) -> bool {
        self.stake.status == Some(true) && self.stake.balance.is_none()
    }
    pub fn show_stake(&self) -> bool {
        !self.stake.empty() || self.stake_failed()
    }
    pub fn stake_failed(&self) -> bool {
        self.stake.status == Some(false)
    }
    pub fn stake_cached(&self) -> bool {
        self.stake.balance.is_some() && self.stake.status != Some(true)
    }
    pub fn stake_change(&self) -> Option<MarketChange> {
        if self.stake_failed() {
            return None;
        }
        MarketChange::holdings(std::iter::once((
            AtomicAmount(self.stake.balance.as_ref()?.number()),
            self.chain().decimals,
            Quote(self.price.as_ref()?.number()),
            Quote(self.previous.as_ref()?.0),
        )))
    }
    pub fn stake_usd(&self) -> Option<String> {
        let amount = AtomicAmount(self.stake.balance.as_ref()?.number());
        Some(mnyawa_chains::usd_balance(
            amount,
            self.chain().decimals,
            &Quote(self.price.as_ref()?.number()),
        ))
    }
    pub fn portfolio_target(&self) -> Target {
        let mut t = self.target();
        if let Scope::Address(_, id) = &mut t.scope
            && self.chain().valid_stake_id(self.stake_id())
        {
            *id = Some(self.stake.id.clone());
        }
        t
    }
}

impl Profile {
    pub fn link_stake(&mut self, index: usize, id: &str) -> Result<()> {
        let a = self.accounts().get(index).ok_or("Unknown account")?;
        let n = a.chain();
        if n.stake_link().is_none() || (!id.is_empty() && !n.valid_stake_id(id)) {
            return Err("Invalid public staking ID");
        }
        if !id.is_empty()
            && self.accounts().iter().enumerate().any(|(i, other)| {
                other.network == a.network
                    && ((i != index
                        && other.stake.id.eq_ignore_ascii_case(id)
                        && matches!(n.slug, "eth" | "avax" | "icp"))
                        || (n.slug == "icp" && other.address.eq_ignore_ascii_case(id)))
            })
        {
            return Err("Already tracked");
        }
        if a.stake_id() == id {
            return Ok(());
        }
        let old = std::mem::replace(
            &mut self.data.accounts[index].stake,
            Stake {
                id: id.into(),
                ..Stake::default()
            },
        );
        let version = self.data.version;
        self.data.version = version.max(14);
        if let Err(e) = self.save() {
            self.data.version = version;
            self.data.accounts[index].stake = old;
            return Err(e);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stake_already_in_payment_balance_is_counted_once() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let n = NETWORKS.iter().find(|n| n.slug == "near").unwrap();
        p.import(n, "fixture.near".into()).unwrap();
        let a = &mut p.data.accounts[0];
        a.balance = Some(Snapshot::new(1_000_000));
        a.stake.balance = Some(Snapshot::new(1_000_000));
        a.price = Some(Snapshot::new(1_000_000_000_000));
        a.network = "ada".into();
        a.previous = Some(Quote(1_250_000_000_000));
        assert_eq!(a.stake_change().unwrap().usd.as_deref(), Some("-$0.25"));
        assert_eq!(
            p.wallet_summary((MAIN, WATCH_ONLY))
                .2
                .unwrap()
                .usd
                .as_deref(),
            Some("-$0.25")
        );
        assert_eq!(p.portfolio_usd(), (Some("$1.00".into()), 0));
    }

    #[test]
    fn migrates_v13_stake_keeps_last_success_and_clears_on_zero() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("watch.json");
        fs::write(&path,br#"{"version":13,"accounts":[{"group":"Main","wallet":"Test","network":"near","address":"fixture.near"}]}"#).unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let target = p.accounts()[0].portfolio_target();
        let readings = |stake| Readings {
            price: Lookup {
                result: Ok((Quote(2_000_000_000_000), 1)),
                used_backup: false,
            },
            balance: Some(Lookup {
                result: Ok(AtomicAmount(520_000_000_000_000_000_000_000)),
                used_backup: false,
            }),
            previous: Some(Quote(1_000_000_000_000)),
            stake: Some(stake),
            hyper: None,
            token_balance: None,
        };
        let amount = 10_250_000_000_000_000_000_000_000;
        p.apply(&target, readings(Ok(AtomicAmount(amount))))
            .unwrap();
        assert_eq!(p.data.version, 14);
        assert_eq!(p.portfolio_usd(), (Some("$21.54".into()), 0));
        assert!(!p.accounts()[0].stake_cached());
        assert_eq!(p.accounts()[0].stake_status(), Some(true));
        assert_eq!(
            p.accounts()[0].stake_change().unwrap().usd.as_deref(),
            Some("+$10.25")
        );
        assert_eq!(
            p.wallet_summary(("Main", "Test")).2.unwrap().usd.as_deref(),
            Some("+$10.77")
        );
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert!(p.accounts()[0].stake_cached());
        assert_eq!(p.accounts()[0].stake_status(), None);
        assert!(p.accounts()[0].stake_change().is_none());
        assert!(
            !p.apply(&target, readings(Err("offline")))
                .unwrap()
                .is_empty()
        );
        assert!(p.accounts()[0].stake_failed());
        assert_eq!(p.accounts()[0].stake_status(), Some(false));
        assert!(p.accounts()[0].stake_change().is_none());
        assert_eq!(p.portfolio_usd().0.unwrap(), "$21.54");
        p.apply(&target, readings(Ok(AtomicAmount(0)))).unwrap();
        assert!(!p.accounts()[0].show_stake());
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.portfolio_usd().0.unwrap(), "$1.04");
        p.apply(&target, readings(Err("offline"))).unwrap();
        assert_eq!(p.portfolio_usd().1, 1);
    }

    #[test]
    fn links_reject_unconfirmed_targets_and_old_responses() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let n = NETWORKS.iter().find(|n| n.slug == "eth").unwrap();
        let i = p
            .import_into(n, format!("0x{}", "ab".repeat(20)), "Main", "Test")
            .unwrap();
        assert!(matches!(
            p.accounts()[i].portfolio_target().scope,
            Scope::Address(_, None)
        ));
        assert!(p.link_stake(i, "../100").is_err());
        p.link_stake(i, "100").unwrap();
        let old = p.accounts()[i].portfolio_target();
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.accounts()[i].stake_id(), "100");
        p.link_stake(i, "").unwrap();
        assert!(!old.matches(&p.accounts()[i]));
    }
}
