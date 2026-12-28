//! Platform-independent portfolio types.
use std::fmt;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct NetworkId(pub String);

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum AssetKind {
    Native,
    Token(String),
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct AssetId {
    pub network: NetworkId,
    pub kind: AssetKind,
}

/// Exact base units for the offline preview. Future adapters must check their
/// own protocol bounds before constructing an amount.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AtomicAmount(pub u128);

impl AtomicAmount {
    pub fn display_units(self, decimals: u8) -> String {
        if decimals == 0 {
            return self.0.to_string();
        }
        let width = usize::from(decimals) + 1;
        let mut digits = format!("{:0width$}", self.0);
        digits.insert(digits.len() - usize::from(decimals), '.');
        digits
    }
}

impl fmt::Display for NetworkId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.0)
    }
}

pub const MAIN: &str = "Main";
pub const WATCH_ONLY: &str = "Watch Only";
pub const NAME_LIMIT: usize = 18;

pub fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= NAME_LIMIT
        && name.trim() == name
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b" ._-".contains(&b))
}

pub fn compact_balance(units: &str) -> String {
    let Some((whole, fraction)) = units.split_once('.') else {
        return units.into();
    };
    let digits = fraction[..fraction.len().min(4)].trim_end_matches('0');
    if !digits.is_empty() {
        format!("{whole}.{digits}")
    } else if whole == "0" && fraction.bytes().any(|b| b != b'0') {
        "<0.0001".into()
    } else {
        whole.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_base_units_without_rounding() {
        assert_eq!(AtomicAmount(0).display_units(2), "0.00");
        assert_eq!(AtomicAmount(1).display_units(8), "0.00000001");
        assert_eq!(AtomicAmount(42).display_units(0), "42");
        assert_eq!(
            AtomicAmount(u128::MAX).display_units(18),
            "340282366920938463463.374607431768211455"
        );
    }
}
