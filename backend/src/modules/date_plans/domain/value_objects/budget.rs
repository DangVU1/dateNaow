//! Budgets in VND (P32). The outing budget is shared by the plan; the gift
//! budget belongs to one person and is never shown to the partner.

use std::fmt;

/// Outing budget bounds (spec §6.5, P32).
pub const MIN_OUTING_VND: i64 = 50_000;
pub const MAX_OUTING_VND: i64 = 100_000_000;
/// Gift budget bounds (P32).
pub const MIN_GIFT_VND: i64 = 0;
pub const MAX_GIFT_VND: i64 = 100_000_000;

/// An amount in VND inside the bounds of its kind.
///
/// `Debug` is written by hand and hides the amount: budgets are never
/// logged (P43).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Budget(i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("budget is out of range")]
pub struct BudgetOutOfRange;

impl Budget {
    /// 50 000 - 100 000 000 VND.
    pub fn outing(vnd: i64) -> Result<Self, BudgetOutOfRange> {
        Self::within(vnd, MIN_OUTING_VND, MAX_OUTING_VND)
    }

    /// 0 - 100 000 000 VND.
    pub fn gift(vnd: i64) -> Result<Self, BudgetOutOfRange> {
        Self::within(vnd, MIN_GIFT_VND, MAX_GIFT_VND)
    }

    fn within(vnd: i64, min: i64, max: i64) -> Result<Self, BudgetOutOfRange> {
        if (min..=max).contains(&vnd) {
            Ok(Self(vnd))
        } else {
            Err(BudgetOutOfRange)
        }
    }

    pub fn vnd(self) -> i64 {
        self.0
    }
}

impl fmt::Debug for Budget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Budget(..)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outing_budget_is_50k_to_100m() {
        assert_eq!(Budget::outing(50_000).map(Budget::vnd), Ok(50_000));
        assert_eq!(
            Budget::outing(100_000_000).map(Budget::vnd),
            Ok(100_000_000)
        );
        for bad in [49_999, 100_000_001, 0, -1, i64::MIN, i64::MAX] {
            assert_eq!(Budget::outing(bad), Err(BudgetOutOfRange), "{bad}");
        }
    }

    #[test]
    fn gift_budget_is_0_to_100m() {
        assert_eq!(Budget::gift(0).map(Budget::vnd), Ok(0));
        assert_eq!(Budget::gift(100_000_000).map(Budget::vnd), Ok(100_000_000));
        for bad in [-1, 100_000_001, i64::MAX] {
            assert_eq!(Budget::gift(bad), Err(BudgetOutOfRange), "{bad}");
        }
    }

    #[test]
    fn debug_hides_the_amount() {
        let debug = format!("{:?}", Budget::gift(4_444_444).expect("valid"));
        assert_eq!(debug, "Budget(..)");
    }
}
