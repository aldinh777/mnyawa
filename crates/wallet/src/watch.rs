//! Versioned, local watch-only profile. No key material or trusted endpoints.
use mnyawa_chains::{Client, NETWORKS, Network, Quote, valuation};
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
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    network: String,
    address: String,
    balance: Option<Snapshot>,
    price: Option<Snapshot>,
}
impl Account {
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
    pub fn value(&self) -> Option<String> {
        Some(valuation(
            AtomicAmount(self.balance.as_ref()?.number()),
            self.chain().decimals,
            &Quote(self.price.as_ref()?.number()),
        ))
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Data {
    version: u8,
    accounts: Vec<Account>,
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
        let data: Data = match File::open(&path) {
            Ok(f) => serde_json::from_reader(f).map_err(|_| INVALID)?,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Data {
                version: 1,
                accounts: vec![],
            },
            Err(_) => return Err(INVALID),
        };
        if data.version != 1 {
            return Err(INVALID);
        }
        for a in &data.accounts {
            if !NETWORKS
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
    fn save(&self) -> Result<()> {
        let mut f =
            tempfile::NamedTempFile::new_in(self.path.parent().unwrap()).map_err(|_| SAVE)?;
        serde_json::to_writer(&mut f, &self.data).map_err(|_| SAVE)?;
        f.as_file().sync_all().map_err(|_| SAVE)?;
        f.persist(&self.path).map_err(|_| SAVE)?;
        Ok(())
    }
    pub fn import(&mut self, n: &Network, address: String) -> Result<usize> {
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
            network: n.slug.to_string(),
            address,
            balance: None,
            price: None,
        });
        if let Err(e) = self.save() {
            self.data.accounts.pop();
            return Err(e);
        }
        Ok(self.data.accounts.len() - 1)
    }
    pub fn refresh(&mut self, index: usize) -> Result<Vec<&'static str>> {
        let client = Client::new()?;
        self.refresh_with(index, |n, a| client.balance(n, a), |n| client.price(n))
    }

    fn refresh_with(
        &mut self,
        index: usize,
        balance: impl FnOnce(&Network, &str) -> Result<AtomicAmount>,
        price: impl FnOnce(&Network) -> Result<(Quote, u64)>,
    ) -> Result<Vec<&'static str>> {
        let account = self.data.accounts.get_mut(index).ok_or("Unknown account")?;
        let network = account.chain();
        let mut errors = vec![];
        match balance(network, &account.address) {
            Ok(v) => account.balance = Some(Snapshot::new(v.0)),
            Err(e) => {
                errors.push("Balance update failed");
                errors.push(e)
            }
        }
        match price(network) {
            Ok((v, time)) => {
                account.price = Some(Snapshot {
                    value: v.0.to_string(),
                    time,
                })
            }
            Err(e) => {
                errors.push("USD price update failed");
                errors.push(e)
            }
        }
        self.save()?;
        Ok(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn version_one_reopens_and_partial_outages_preserve_snapshots() {
        let dir = tempfile::tempdir().unwrap();
        let mut p = Profile::open(dir.path()).unwrap();
        let n = NETWORKS.iter().find(|n| n.slug == "base").unwrap();
        let i = p.import(n, format!("0x{}", "10".repeat(20))).unwrap();
        assert!(Profile::open(dir.path()).is_err());
        p.refresh_with(
            i,
            |_, _| Ok(AtomicAmount(1_500_000_000_000_000_000)),
            |_| Ok((Quote(2_000_000_000_000), 123)),
        )
        .unwrap();
        assert_eq!(p.accounts()[0].value().unwrap(), "3.00");
        let errors = p
            .refresh_with(
                i,
                |_, _| Err("offline"),
                |_| Ok((Quote(3_000_000_000_000), 456)),
            )
            .unwrap();
        assert!(errors.contains(&"offline"));
        drop(p);
        let mut p = Profile::open(dir.path()).unwrap();
        assert_eq!(p.accounts()[0].value().unwrap(), "4.50");
        p.refresh_with(i, |_, _| Ok(AtomicAmount(0)), |_| Err("timeout"))
            .unwrap();
        assert_eq!(p.accounts()[0].price(), Some(("3.00".into(), 456)));
        assert_eq!(p.accounts()[0].value().unwrap(), "0.00");
    }
}
