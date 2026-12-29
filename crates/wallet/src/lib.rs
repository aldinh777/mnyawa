//! Local portfolio state. A missing balance is distinct from a confirmed zero.
use mnyawa_domain::{AssetId, AtomicAmount};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct HoldingId {
    pub account: String,
    pub asset: AssetId,
}

#[derive(Default)]
pub struct Portfolio {
    balances: BTreeMap<HoldingId, AtomicAmount>,
}

impl Portfolio {
    pub fn record_balance(&mut self, id: HoldingId, amount: AtomicAmount) {
        self.balances.insert(id, amount);
    }

    pub fn balance(&self, id: &HoldingId) -> Option<AtomicAmount> {
        self.balances.get(id).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mnyawa_domain::{AssetKind, NetworkId};

    fn holding(account: &str, network: &str) -> HoldingId {
        HoldingId {
            account: account.into(),
            asset: AssetId {
                network: NetworkId(network.into()),
                kind: AssetKind::Native,
            },
        }
    }

    #[test]
    fn updates_only_the_selected_account_network_and_asset() {
        let mut portfolio = Portfolio::default();
        let first = holding("a", "one");
        let second = holding("a", "two");
        let other = holding("b", "one");
        let mut token = first.clone();
        token.asset.kind = AssetKind::Token("sample".into());
        for (i, id) in [&first, &second, &other, &token].into_iter().enumerate() {
            portfolio.record_balance(id.clone(), AtomicAmount(i as u128 + 1));
        }
        portfolio.record_balance(first.clone(), AtomicAmount(0));
        assert_eq!(portfolio.balance(&first), Some(AtomicAmount(0)));
        assert_eq!(portfolio.balance(&second), Some(AtomicAmount(2)));
        assert_eq!(portfolio.balance(&other), Some(AtomicAmount(3)));
        assert_eq!(portfolio.balance(&token), Some(AtomicAmount(4)));
        assert_eq!(portfolio.balance(&holding("b", "two")), None);
    }
}
pub mod seal;
#[cfg(not(target_arch = "wasm32"))]
pub mod watch;
