use rust_decimal::Decimal;
use rust_decimal_macros::dec;
use std::str::FromStr;

use crate::data::store::FundingRateRow;

/// Evaluate whether it's a good time to enter a position.
#[derive(Debug)]
pub struct EntryTiming {
    /// Minimum consecutive hours of elevated funding before entry
    pub min_persistence: u32,
    /// Minimum funding rate to consider
    pub min_rate: Decimal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimingDecision {
    Enter,
    Wait,
    Skip, // not worth it
}

impl EntryTiming {
    pub fn new(min_persistence: u32, min_rate: Decimal) -> Self {
        Self {
            min_persistence,
            min_rate,
        }
    }

    /// Check if recent funding rates support entry.
    pub fn evaluate(&self, rates: &[FundingRateRow]) -> TimingDecision {
        if rates.is_empty() {
            return TimingDecision::Skip;
        }

        // Count consecutive elevated rates from the end
        let consecutive = rates
            .iter()
            .rev()
            .take_while(|r| {
                Decimal::from_str(&r.rate)
                    .map(|d| d.abs() >= self.min_rate)
                    .unwrap_or(false)
            })
            .count() as u32;

        if consecutive >= self.min_persistence {
            TimingDecision::Enter
        } else if consecutive > 0 {
            TimingDecision::Wait // building up, might enter soon
        } else {
            TimingDecision::Skip
        }
    }
}

/// Evaluate whether it's time to exit a position.
pub struct ExitTiming {
    /// Exit if funding drops below this rate
    pub exit_threshold: Decimal,
    /// Exit on funding flip
    pub exit_on_flip: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExitDecision {
    Hold,
    ExitFundingFlip,
    ExitBelowThreshold,
}

impl ExitTiming {
    pub fn new(exit_threshold: Decimal, exit_on_flip: bool) -> Self {
        Self {
            exit_threshold,
            exit_on_flip,
        }
    }

    /// Check if current funding rate warrants exit.
    /// `entry_direction_positive` is true if we entered expecting positive funding.
    pub fn evaluate(
        &self,
        current_rate: Decimal,
        entry_direction_positive: bool,
    ) -> ExitDecision {
        // Funding flip: rate sign changed from entry
        if self.exit_on_flip {
            let flipped = if entry_direction_positive {
                current_rate < dec!(0)
            } else {
                current_rate > dec!(0)
            };
            if flipped {
                return ExitDecision::ExitFundingFlip;
            }
        }

        // Below threshold
        if current_rate.abs() < self.exit_threshold {
            return ExitDecision::ExitBelowThreshold;
        }

        ExitDecision::Hold
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_rates(values: &[&str]) -> Vec<FundingRateRow> {
        values
            .iter()
            .enumerate()
            .map(|(i, r)| FundingRateRow {
                coin: "ETH".to_string(),
                rate: r.to_string(),
                premium: "0".to_string(),
                timestamp: (i as u64) * 3600000,
            })
            .collect()
    }

    #[test]
    fn test_entry_timing_enough_persistence() {
        let timing = EntryTiming::new(3, dec!(0.0001));
        let rates = make_rates(&["0.0002", "0.0002", "0.0002", "0.0002"]);
        assert_eq!(timing.evaluate(&rates), TimingDecision::Enter);
    }

    #[test]
    fn test_entry_timing_not_enough_persistence() {
        let timing = EntryTiming::new(3, dec!(0.0001));
        let rates = make_rates(&["0.00001", "0.0002", "0.0002"]);
        assert_eq!(timing.evaluate(&rates), TimingDecision::Wait);
    }

    #[test]
    fn test_entry_timing_skip_low_rates() {
        let timing = EntryTiming::new(3, dec!(0.0001));
        let rates = make_rates(&["0.00001", "0.00001", "0.00001"]);
        assert_eq!(timing.evaluate(&rates), TimingDecision::Skip);
    }

    #[test]
    fn test_entry_timing_empty() {
        let timing = EntryTiming::new(3, dec!(0.0001));
        assert_eq!(timing.evaluate(&[]), TimingDecision::Skip);
    }

    #[test]
    fn test_exit_on_funding_flip() {
        let timing = ExitTiming::new(dec!(0), true);
        assert_eq!(
            timing.evaluate(dec!(-0.0001), true),
            ExitDecision::ExitFundingFlip
        );
    }

    #[test]
    fn test_exit_below_threshold() {
        let timing = ExitTiming::new(dec!(0.00005), false);
        assert_eq!(
            timing.evaluate(dec!(0.00001), true),
            ExitDecision::ExitBelowThreshold
        );
    }

    #[test]
    fn test_hold_when_above_threshold() {
        let timing = ExitTiming::new(dec!(0.00005), true);
        assert_eq!(timing.evaluate(dec!(0.0002), true), ExitDecision::Hold);
    }
}
