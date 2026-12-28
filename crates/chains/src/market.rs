//! Market movement at fixed quantities. Keep full precision until display.
use crate::Quote;
use mnyawa_domain::AtomicAmount;
use num_bigint::BigUint;
use std::cmp::Ordering;

impl Quote {
    pub fn unit_price(&self) -> String {
        let digits = match self.0 {
            1_000_000_000_000_000.. => 0,
            10_000_000_000_000.. => 2,
            1_000_000_000_000.. => 4,
            _ => 6,
        };
        let scale = 10u128.pow(12 - digits);
        let rounded = self.0 / scale + u128::from(self.0 % scale >= scale / 2);
        if rounded == 0 && self.0 != 0 {
            return "<$0.000001".into();
        }
        if digits == 0 {
            let mut value = rounded.to_string();
            for i in (1..value.len()).rev().skip(2).step_by(3) {
                value.insert(i, ',');
            }
            return format!("${value}");
        }
        let mut value = format!("{rounded:0width$}", width = digits as usize + 1);
        value.insert(value.len() - digits as usize, '.');
        format!("${value}")
    }
}

pub struct MarketChange {
    pub direction: Ordering,
    pub percent: String,
    pub usd: Option<String>,
}

impl MarketChange {
    pub fn price(now: Quote, previous: Quote) -> Option<Self> {
        Self::calculate(now.0.into(), previous.0.into(), None)
    }

    /// Sum unrounded values at both prices before computing the percentage.
    pub fn holdings(
        entries: impl Iterator<Item = (AtomicAmount, u8, Quote, Quote)>,
    ) -> Option<Self> {
        let mut current = BigUint::default();
        let mut past = BigUint::default();
        let mut precision = 0;
        for (amount, decimals, now, previous) in entries {
            if decimals > precision {
                let scale = BigUint::from(10u8).pow(u32::from(decimals - precision));
                current *= &scale;
                past *= scale;
                precision = decimals;
            }
            let units =
                BigUint::from(amount.0) * BigUint::from(10u8).pow(u32::from(precision - decimals));
            current += &units * now.0;
            past += units * previous.0;
        }
        let cents = BigUint::from(10u8).pow(u32::from(precision) + 10);
        Self::calculate(current, past, Some(cents))
    }

    fn calculate(current: BigUint, past: BigUint, cents: Option<BigUint>) -> Option<Self> {
        if past == BigUint::default() {
            return None;
        }
        let direction = current.cmp(&past);
        let (sign, delta) = match direction {
            Ordering::Less => ("-", &past - current),
            Ordering::Greater => ("+", current - &past),
            Ordering::Equal => ("", BigUint::default()),
        };
        let percent = super::provider::format_cents(&delta * 10_000u32, past);
        let usd = cents.map(|scale| {
            if delta != BigUint::default() && delta < scale {
                format!("{sign}<$0.01")
            } else {
                format!("{sign}${}", super::provider::format_cents(delta, scale))
            }
        });
        Some(Self {
            direction,
            percent: format!("{sign}{percent}%"),
            usd,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const USD: u128 = 1_000_000_000_000;
    #[test]
    fn tiered_price_precision_and_grouping() {
        for (value, expected) in [
            (48_515 * USD, "$48,515"),
            (1_234_567 * USD + USD / 2, "$1,234,568"),
            (1000 * USD, "$1,000"),
            (121_243 * USD / 10_000, "$12.12"),
            (10 * USD, "$10.00"),
            (USD, "$1.0000"),
            (1_234_550_000_000, "$1.2346"),
            (8_167_000_000, "$0.008167"),
            (1, "<$0.000001"),
        ] {
            assert_eq!(Quote(value).unit_price(), expected);
        }
    }

    #[test]
    fn changes_use_exact_weighted_values() {
        let change = MarketChange::holdings(
            [
                (AtomicAmount(1), 0, Quote(80 * USD), Quote(100 * USD)),
                (AtomicAmount(200_000_000), 8, Quote(6 * USD), Quote(5 * USD)),
            ]
            .into_iter(),
        )
        .unwrap();
        assert_eq!(change.percent, "-16.36%");
        assert_eq!(change.usd.as_deref(), Some("-$18.00"));
        let up = MarketChange::price(Quote(u128::MAX), Quote(u128::MAX / 2)).unwrap();
        assert_eq!(up.percent, "+100.00%");
        assert!(MarketChange::price(Quote(10), Quote(0)).is_none());
    }
}
