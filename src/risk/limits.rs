use rust_decimal::Decimal;
use rust_decimal_macros::dec;

use crate::config::RiskConfig;
use crate::data::PositionTracker;

/// Result of a position size limit check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LimitCheck {
    Allowed,
    ExceedsPositionLimit,
    ExceedsTotalExposure,
    ExceedsMaxPairs,
}

/// Check if a new position would violate risk limits.
pub fn check_new_position(
    config: &RiskConfig,
    tracker: &PositionTracker,
    new_position_usd: Decimal,
) -> LimitCheck {
    // Per-position limit
    if new_position_usd > config.max_position_usd {
        return LimitCheck::ExceedsPositionLimit;
    }

    // Total exposure limit
    let current_exposure = tracker.total_margin_used();
    if current_exposure + new_position_usd > config.max_total_exposure_usd {
        return LimitCheck::ExceedsTotalExposure;
    }

    // Max pairs
    if tracker.count() >= config.max_pairs {
        return LimitCheck::ExceedsMaxPairs;
    }

    LimitCheck::Allowed
}

/// Compute the maximum position size allowed given current state.
pub fn max_allowed_position(config: &RiskConfig, tracker: &PositionTracker) -> Decimal {
    if tracker.count() >= config.max_pairs {
        return dec!(0);
    }

    let remaining_exposure = config.max_total_exposure_usd - tracker.total_margin_used();
    remaining_exposure.min(config.max_position_usd).max(dec!(0))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn test_config() -> RiskConfig {
        RiskConfig {
            max_position_usd: dec!(10000),
            max_total_exposure_usd: dec!(50000),
            max_pairs: 5,
            max_margin_usage: 0.70,
            margin_warning: 0.50,
            auto_deleverage_at: 0.80,
            funding_flip_exit: true,
            max_hourly_loss_usd: dec!(500),
            max_daily_loss_usd: dec!(2000),
            max_consecutive_losses: 3,
            max_correlated_exposure: 0.60,
        }
    }

    #[test]
    fn test_allowed_position() {
        let config = test_config();
        let tracker = PositionTracker::new();
        assert_eq!(
            check_new_position(&config, &tracker, dec!(5000)),
            LimitCheck::Allowed
        );
    }

    #[test]
    fn test_exceeds_position_limit() {
        let config = test_config();
        let tracker = PositionTracker::new();
        assert_eq!(
            check_new_position(&config, &tracker, dec!(15000)),
            LimitCheck::ExceedsPositionLimit
        );
    }

    #[test]
    fn test_max_allowed_empty_tracker() {
        let config = test_config();
        let tracker = PositionTracker::new();
        assert_eq!(max_allowed_position(&config, &tracker), dec!(10000));
    }
}
